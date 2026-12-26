# Wang for OpenIDEA

For [OpenIDEA](https://openidea.sh/en) plugin API 1.21+, not IntelliJ or Open VSX.
In Settings → Plugins → ⚙ → Install Plugin from Package File select the Wang .oiplugin.
Local builds are unsigned. Select Wang under Code Style → Formatter → Plugin Formatters.

Includes .wang detection, comments, four-space indentation, lexical highlighting, full-document formatting, current-file definition, hover, occurrence highlights, local rename and syntax diagnostics for unsaved documents. Runs the Wang parser and formatter in a sandboxed component without network or process permissions. No LSP or cross-file refactoring.

Diagnostics come from the same parser as `wang check`, keep stable Wang diagnostic codes, and map byte spans to UTF-16 editor ranges (including non-BMP text). `.script.wang` buffers get syntax validation too.

Build via the parent checkout (uses `editors/openidea` and the pinned OpenIDEA SDK). The independent repository is linked by `.gitmodules` in the main Wang checkout; push here first, then update the parent gitlink and run `pwsh -NoProfile -File ./editors/build.ps1 -IdeHome <OpenIDEA installation>`. See the [parent update guide](https://github.com/neko233-com/wang/blob/main/docs/editor-plugins.md). MIT.
