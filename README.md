# Wang for OpenIDEA

For [OpenIDEA](https://openidea.sh/en) plugin API 1.21+, not IntelliJ or Open VSX.
In Settings → Plugins → ⚙ → Install Plugin from Package File select the Wang .oiplugin.
Local builds are unsigned. Select Wang under Code Style → Formatter → Plugin Formatters.

Includes .wang detection, comments, four-space indentation, lexical highlighting, full-document formatting, current-file definition, hover, occurrence highlights and local rename. Runs the Wang parser and formatter in a sandboxed component without network or process permissions. No LSP or cross-file refactoring.

Build via the [parent checkout](https://github.com/neko233-com/wang/blob/main/docs/editor-plugins.md). It supplies wang-core, pinned SDK, integration tests and the version. MIT.
