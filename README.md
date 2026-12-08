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

## "Access is denied" in the terminal?

The words just before the message tell you which of these it is:

- **The terminal says `C:\Windows\System32>`** (common when it was opened "as administrator"). It's in the
  wrong place. Close it, open the unzipped `steady-budget` folder in File Explorer, click the address bar,
  type `cmd` and press Enter. That opens a terminal already inside the folder. Then run `cargo run --release`.
- **`An Application Control policy has blocked this file (os error 4551)`**, or **`Access is denied. (os error 5)`**
  while compiling. Windows security (Smart App Control, Defender or antivirus) is blocking the small helper
  programs Rust makes while building. Easiest fixes, in order:
  1. Run the same command again — it often works the second time.
  2. Move the folder out of OneDrive / Downloads / Desktop to something like `C:\steady-budget` and build there
     (OneDrive can lock files while it syncs them).
  3. In *Windows Security → Virus & threat protection → Manage settings → Exclusions*, add the folder.
  Turning off Smart App Control also works but can't be turned back on, so only do that if you're comfortable.
- **`git clone` says access denied / repository not found.** The repository is private; sign in first
  (`gh auth login`) or just use **Download ZIP** from the GitHub page instead.
- **Trying to run it from inside the zip.** Extract the zip first (see above).

## Note for Windows GNU toolchain users

On a machine without a working GNU `dlltool`, builds may need a local `.cargo/config.toml`
pointing `-C dlltool=...` at one. That file is not included because it holds a local path.
The default Windows (MSVC) toolchain from rustup doesn't need it.
