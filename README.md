# Steady — debt & budget planner

A desktop app (Rust + egui) that keeps all your debts in one place with colour-coded interest rates,
charts, calming affirmations, income / living costs / assets, payment plans with a chosen focus
(highest interest first, smallest balance first, biggest interest cost, largest balance, or your own order),
and payment reminders.

## Run

    cargo run --release

Your data is saved as JSON in your user data folder (`SteadyBudget/data.json`).

`--screenshot <file.png>` starts the app, draws about 120 frames, saves a picture and exits.

## Note for Windows GNU toolchain users

On a machine without a working GNU `dlltool`, builds may need a local `.cargo/config.toml`
pointing `-C dlltool=...` at one. That file is not included because it holds a local path.
