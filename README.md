# Glass Shell

A parallel-running desktop UI concept built with Rust, Tauri 2, React, TypeScript, and CSS. This first screen is a visual prototype; it does not replace Explorer or launch Windows apps yet.

## Run on Windows

1. Install Rust with rustup and the Microsoft C++ Build Tools workload. Tauri's Windows setup also needs WebView2 (normally already present on Windows 10/11).
2. Install Node.js LTS.
3. In this folder run `npm install`.
4. Run `npm run tauri dev` to open the native desktop preview.
5. Run `npm run tauri build` to create a Windows installer bundle.

The first milestone is a normal app window running alongside Explorer. Later milestones can add transparent always-on-top panels, startup registration, and Windows system integrations.
