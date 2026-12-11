# JSON Formatter

A web-based JSON formatter and visualizer built with **Rust**, **Leptos**, and **WebAssembly**. Parse, format, and explore JSON data through multiple visualization modes — all running client-side in your browser.

![License](https://img.shields.io/badge/license-MIT-blue)
![Rust](https://img.shields.io/badge/rust-stable-orange)
![WASM](https://img.shields.io/badge/target-wasm32-purple)

## Features

- **JSON Input** — Paste JSON or upload `.json` files with instant validation
- **Format & Minify** — Prettify or compact your JSON with one click
- **5 Visualization Modes**:
  - 🌲 **Tree View** — Collapsible tree with type badges, color-coded values, and expand/collapse-all controls
  - 📊 **Graph View** — Card-style horizontal layout showing relationships with zoom/pan controls and SVG download
  - 📋 **Table View** — Sortable table for JSON arrays of objects with nested value tooltips
  - 📐 **Schema View** — Inferred JSON schema showing types, nested structures, and array element types
  - 🔗 **Entity View** — Connected entity cards showing instance data flow with SVG download
- **Compare Mode** — Side-by-side JSON A/B comparison with two presentations: a color-coded change list (`+` added, `-` removed, `~` modified, `T` type-changed) and a side-by-side diff-colored tree where added/removed subtrees and modified values are highlighted in place; JSONPath labels, prev/next difference navigation (scrolls both trees to the current change), ignore-path patterns (e.g. `$.items[*].updatedAt`), and array-order-insensitive matching
- **Dark Theme** — Catppuccin Mocha palette with consistent color coding across all views
- **100% Client-Side** — No server required; all processing happens in your browser via WebAssembly

## Tech Stack

| Component | Technology |
|---|---|
| UI Framework | Leptos 0.8 (CSR) |
| Build Tool | Trunk |
| JSON Parsing | serde_json |
| WASM Runtime | wasm-bindgen |
| Styling | Custom CSS with CSS variables |

## Quick Start

### Prerequisites

- **Rust stable** with `wasm32-unknown-unknown` target
- **Trunk** build tool

```bash
# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add wasm32-unknown-unknown

# Install Trunk
cargo install trunk --locked
```

### Development

```bash
trunk serve
```

Opens the app at `http://127.0.0.1:8080/` with hot reload enabled. Code changes automatically rebuild and refresh the browser.

### Production Build

```bash
trunk build --release
```

Creates an optimized static bundle in the `dist/` directory, ready for deployment to any static file server.

## Project Structure

```
├── src/
│   ├── main.rs              # Entry point, mounts Leptos app
│   ├── lib.rs               # Library root
│   ├── app.rs               # Root App component with shared state
│   ├── components/
│   │   ├── mod.rs
│   │   ├── json_input.rs    # Textarea, file upload, format/minify buttons
│   │   ├── view_tabs.rs     # Tab bar for switching views
│   │   ├── tree_view.rs     # Collapsible tree visualization
│   │   ├── graph_view.rs    # SVG card-style graph with zoom/pan
│   │   ├── table_view.rs    # Sortable HTML table for arrays
│   │   ├── schema_view.rs   # Inferred JSON schema display
│   │   ├── entity_view.rs   # Connected entity cards
│   │   ├── compare_view.rs  # Side-by-side JSON diff with change list
│   │   └── diff_tree_view.rs # Side-by-side diff-colored tree rendering
│   ├── services/
│   │   ├── mod.rs
│   │   ├── json_parser.rs   # JSON parsing with error locations
│   │   └── json_diff.rs     # Recursive JSON diff engine with ignore patterns
│   └── styles/
│       └── app.css          # Dark theme styles
├── index.html               # HTML entry point
├── Trunk.toml               # Trunk build configuration
├── Cargo.toml               # Rust dependencies
└── .github/workflows/
    └── release.yml          # CI/CD for releases and GitHub Pages
```

## Deployment

### Static Hosting

The `dist/` directory contains only static files (HTML, CSS, WASM, JS). Serve it with any static file server:

**Nginx example:**
```nginx
server {
    listen 80;
    server_name your-domain.com;
    root /path/to/json-formatter/dist;
    index index.html;

    types {
        application/wasm wasm;
    }

    location / {
        try_files $uri $uri/ /index.html;
    }

    gzip on;
    gzip_types text/css application/javascript application/wasm image/svg+xml;
}
```

### GitHub Pages

The release workflow automatically deploys to GitHub Pages:

1. Go to **Repository Settings → Pages**
2. Under **Source**, select **GitHub Actions**
3. Push a version tag to trigger deployment:
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```

The app will be available at `https://<username>.github.io/json-formatter/`.

### GitHub Releases

Pushing a `v*` tag triggers the release workflow, which:
1. Builds the app with `trunk build --release`
2. Creates a GitHub Release with the `dist/` ZIP attached
3. Auto-generates release notes
4. Deploys to GitHub Pages (if enabled)

## Browser Support

Any modern browser with WebAssembly support:
- Chrome 69+
- Firefox 79+
- Safari 14.1+
- Edge 79+

## License

MIT
