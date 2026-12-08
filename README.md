# Steady — debt & budget planner

A desktop app (Rust + egui) that keeps all your debts in one place with colour-coded interest rates,
charts, calming affirmations, income / living costs / assets, payment plans with a chosen focus
(highest interest first, smallest balance first, biggest interest cost, largest balance, or your own order),
and payment reminders.

## Download it

This is a Rust *project* (a folder of files), not a single file.

**Easiest — as a zip:**
1. Sign in to GitHub and open this repository's page.
2. Click the green **Code** button, then **Download ZIP**.
3. Unzip it (see below).

**How to unzip:**
- **Windows:** open your Downloads folder, right-click the zip file (`steady-budget-main.zip`), choose
  **Extract All…**, then **Extract**. A normal folder with the same name opens. (On Windows 11 you can
  also pick *Show more options* if you don't see it.)
- **Mac:** double-click the zip file; the folder appears next to it.
- **Linux:** right-click → *Extract Here*, or run `unzip steady-budget-main.zip` in a terminal.

You can't run the app from inside the zip — extract it first.

**Or with git:** `git clone https://github.com/nates1018-web/steady-budget.git`
(the repository is private, so you need to be signed in as its owner).

## Run it

1. Install Rust from https://rustup.rs (one-time).
2. Open a terminal in the unzipped folder and run:

        cargo run --release

The first build takes a few minutes. Your data is saved as JSON in your user data folder
(`SteadyBudget/data.json`).

`--screenshot <file.png>` starts the app, draws about 120 frames, saves a picture and exits.

## Note for Windows GNU toolchain users

On a machine without a working GNU `dlltool`, builds may need a local `.cargo/config.toml`
pointing `-C dlltool=...` at one. That file is not included because it holds a local path.
The default Windows (MSVC) toolchain from rustup doesn't need it.
