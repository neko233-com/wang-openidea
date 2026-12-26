use openidea_plugin::{
    Error, Invocation, Location, Plugin, Position, Range, Severity, TextEdit,
    diagnostics::{Diagnostic, DiagnosticsProvider},
    hover::{Hover, HoverProvider},
    language_features::{Document, FormatOptions, LanguageFeatures},
    providers::{PrepareRename, Providers, RenameProvider},
    register_plugin,
    syntax::{Highlight, SyntaxProvider, Token},
    text,
};
use wang_core::{
    editor::{Index, highlights},
    formatter::{format_source, validate_syntax},
    parser::parse_file,
    source::{Severity as WangSeverity, SourceFile},
};

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (offset, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(offset + 1);
        }
    }
    starts
}

fn position_at(text: &str, starts: &[usize], offset: usize) -> Position {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let line = starts.partition_point(|&start| start <= offset) - 1;
    let col = text[starts[line]..offset].encode_utf16().count();
    Position::new(line as u32, col as u32)
}

fn range_at(text: &str, starts: &[usize], start: u32, end: u32) -> Range {
    let start = start as usize;
    let end = (end as usize).max(start);
    Range::new(
        position_at(text, starts, start),
        position_at(text, starts, end),
    )
}

#[derive(Default)]
struct Wang;

impl Plugin for Wang {
    fn run_command(
        &mut self,
        id: &str,
        _: &Invocation,
        _: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(format!("Unknown command: {id}").into())
    }
}

impl SyntaxProvider for Wang {
    fn highlights(&mut self, _: &str, text: &str) -> Vec<Token> {
        highlights(text)
            .into_iter()
            .map(|(a, b, k)| Token {
                range: a..b,
                kind: match k {
                    "keyword" => Highlight::Keyword,
                    "function" => Highlight::Function,
                    "type" => Highlight::Type,
                    "namespace" => Highlight::Namespace,
                    "annotation" => Highlight::Attribute,
                    "field" => Highlight::Property,
                    "comment" => Highlight::Comment,
                    "number" => Highlight::Number,
                    "string" => Highlight::String,
                    "constant" => Highlight::Constant,
                    "operator" => Highlight::Operator,
                    _ => Highlight::Variable,
                },
            })
            .collect()
    }
}

struct Binding {
    label: String,
    kind: &'static str,
    ranges: Vec<Range>,
    selected: Range,
}

fn binding(doc: &Document, at: Position, rename: Option<&str>) -> Result<Binding, Error> {
    let offset = text::offset(&doc.text, at).ok_or("Invalid cursor")?;
    let pos = doc.text[..offset].encode_utf16().count();
    let index = Index::new(&doc.text)?;
    let symbol = index.query(pos, rename)?;
    let mut starts = vec![0];
    let mut units = 0;
    for c in doc.text.chars() {
        units += c.len_utf16();
        if c == '\n' {
            starts.push(units);
        }
    }
    let mut ranges = Vec::new();
    let mut selected = None;
    for &p in &symbol.offsets {
        let line = starts.partition_point(|&n| n <= p) - 1;
        let col = (p - starts[line]) as u32;
        let end = col + symbol.name.encode_utf16().count() as u32;
        let range = Range::new(
            Position::new(line as u32, col),
            Position::new(line as u32, end),
        );
        if range.start <= at && at < range.end {
            selected = Some(range);
        }
        ranges.push(range);
    }
    Ok(Binding {
        label: symbol.name.clone(),
        kind: symbol.kind,
        ranges,
        selected: selected.ok_or("No symbol")?,
    })
}

impl Providers for Wang {
    fn definition(&mut self, doc: &Document, at: Position) -> Vec<Location> {
        binding(doc, at, None)
            .map(|b| {
                vec![Location {
                    path: doc.path.clone(),
                    range: b.ranges[0],
                }]
            })
            .unwrap_or_default()
    }
}

impl HoverProvider for Wang {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> {
        let b = binding(doc, at, None).ok()?;
        Some(
            Hover::new(format!(
                "`{} {}` · line {}",
                b.kind,
                b.label,
                b.ranges[0].start.line + 1
            ))
            .range(b.selected),
        )
    }
}

impl RenameProvider for Wang {
    fn prepare_rename(&mut self, doc: &Document, at: Position) -> Option<PrepareRename> {
        let b = binding(doc, at, None).ok()?;
        matches!(b.kind, "local" | "loop" | "parameter").then_some(PrepareRename {
            range: b.selected,
            placeholder: Some(b.label),
        })
    }

    fn rename(
        &mut self,
        doc: &Document,
        at: Position,
        name: &str,
    ) -> Result<Vec<(String, Vec<TextEdit>)>, Error> {
        let b = binding(doc, at, Some(name))?;
        Ok(vec![(
            doc.path.clone(),
            b.ranges
                .into_iter()
                .map(|range| TextEdit {
                    range,
                    text: name.to_string(),
                })
                .collect(),
        )])
    }
}

impl LanguageFeatures for Wang {
    fn document_highlights(
        &mut self,
        doc: &Document,
        at: Position,
    ) -> Vec<openidea_plugin::language_features::Highlight> {
        binding(doc, at, None)
            .map(|b| {
                b.ranges
                    .into_iter()
                    .map(|range| openidea_plugin::language_features::Highlight {
                        range,
                        kind: "text".into(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn format(
        &mut self,
        doc: &Document,
        range: Option<Range>,
        _: FormatOptions,
    ) -> Result<Vec<TextEdit>, Error> {
        if range.is_some() {
            return Err("Wang supports full-document formatting only".into());
        }
        let path = std::path::Path::new(&doc.path);
        let text = &doc.text;
        validate_syntax(path, text)?;
        let output = format_source(text);
        if !output.changed {
            return Ok(vec![]);
        }
        validate_syntax(path, &output.text)?;
        let line = text.bytes().filter(|&b| b == b'\n').count();
        let column = text
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .encode_utf16()
            .count();
        Ok(vec![TextEdit {
            range: Range::new(
                Position::default(),
                Position::new(line as u32, column as u32),
            ),
            text: output.text,
        }])
    }
}

impl DiagnosticsProvider for Wang {
    fn diagnostics(&mut self, doc: &Document) -> Vec<Diagnostic> {
        let starts = line_starts(&doc.text);
        let is_script = doc.path.ends_with(".script.wang");
        if is_script {
            return validate_syntax(std::path::Path::new(&doc.path), &doc.text)
                .err()
                .map(|message| Diagnostic {
                    range: Range::default(),
                    severity: Severity::Error,
                    message,
                    code: Some("E_SYNTAX".into()),
                    source: Some("wang".into()),
                    unnecessary: false,
                    deprecated: false,
                    related: Vec::new(),
                })
                .into_iter()
                .collect();
        }
        let file = SourceFile::new(&doc.path, doc.text.clone());
        parse_file(file)
            .1
            .into_iter()
            .map(|diagnostic| {
                let (start, end) = diagnostic
                    .span
                    .map(|span| (span.start, span.end))
                    .unwrap_or((0, 0));
                Diagnostic {
                    range: range_at(&doc.text, &starts, start, end),
                    severity: match diagnostic.severity {
                        WangSeverity::Error => Severity::Error,
                        WangSeverity::Warning => Severity::Warning,
                    },
                    message: diagnostic.message,
                    code: diagnostic.code.or_else(|| Some("E_SYNTAX".into())),
                    source: Some("wang".into()),
                    unnecessary: false,
                    deprecated: false,
                    related: Vec::new(),
                }
            })
            .collect()
    }
}

register_plugin!(Wang, syntax, language_features, providers, hover, rename, diagnostics);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_and_rename() {
        let doc = Document {
            text: "// 🐾\nfn f(n: int) { Io.Println(\"{n}\"); }".into(),
            ..Default::default()
        };
        let at = Position::new(1, 28);
        assert_eq!(
            Wang.definition(&doc, at)[0].range.start,
            Position::new(1, 5)
        );
        assert_eq!(Wang.document_highlights(&doc, at).len(), 2);
        assert_eq!(Wang.rename(&doc, at, "count").unwrap()[0].1.len(), 2);
        assert!(Wang.rename(&doc, at, "fn").is_err());
    }

    #[test]
    fn reports_syntax_diagnostics_with_utf16_ranges() {
        let doc = Document {
            path: "/project/main.wang".into(),
            text: "// 🐾\nfn main() {\n    let n = ;\n}".into(),
            ..Default::default()
        };
        let diagnostics = Wang.diagnostics(&doc);
        assert!(!diagnostics.is_empty());
        let first = &diagnostics[0];
        assert_eq!(first.source.as_deref(), Some("wang"));
        assert_eq!(first.severity, Severity::Error);
        assert_eq!(first.range.start.line, 2);
        assert!(first.range.start.character <= 14);
        assert!(first.range.end >= first.range.start);
        assert!(first.code.as_deref().is_some_and(|code| code.starts_with("E_")));
        assert!(diagnostics
            .iter()
            .all(|item| item.code.as_deref().is_some_and(|code| code.starts_with("E_"))));
        let script = Document {
            path: "/project/run.script.wang".into(),
            text: "fn broken(".into(),
            ..Default::default()
        };
        assert!(!Wang.diagnostics(&script).is_empty());
        let clean = Document {
            path: "/project/ok.wang".into(),
            text: "fn main() {\n    Io.Println(\"ok\");\n}".into(),
            ..Default::default()
        };
        assert!(Wang.diagnostics(&clean).is_empty());
    }

    #[test]
    fn offsets_and_formatting() {
        let mut doc = Document {
            text: "fn main() {\r\nlet n = 1;\r\n} //🐾".into(),
            ..Default::default()
        };
        let options = FormatOptions {
            tab_size: 2,
            insert_spaces: false,
        };
        let edits = Wang.format(&doc, None, options.clone()).unwrap();
        assert_eq!(edits[0].range.end, Position::new(2, 6));
        assert_eq!(edits[0].text, "fn main() {\r\n    let n = 1;\r\n} //🐾");
        assert!(
            Wang.format(&doc, Some(edits[0].range), options.clone())
                .is_err()
        );
        doc.text = edits[0].text.clone();
        assert!(Wang.format(&doc, None, options.clone()).unwrap().is_empty());
        doc.text = "fn main() { let a = ; }".into();
        assert!(Wang.format(&doc, None, options).is_err());
        let text = "// 汪\nfn main() {}";
        let tokens = Wang.highlights("wang", text);
        assert_eq!(&text[tokens[0].range.clone()], "// 汪");
        assert_eq!(&text[tokens[1].range.clone()], "fn");
    }
}
