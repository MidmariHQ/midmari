.DEFAULT_GOAL := help
.PHONY: help setup build run check fix bundle app installer package windows android phone ios iphone measure

help: ## Show the commands
	@awk -F ':.*## ' '/^[a-z]+:.*## / { printf "make %-9s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

setup: ## Install the tools, and the checks before each commit (needs pre-commit)
	cargo install cargo-deny --version 0.22.3 --locked
	cargo install cargo-about --version 0.9.3 --locked --features cli
	cargo install cargo-bundle --version 0.12.0 --locked
	pre-commit install --install-hooks

build: ## Build the app
	cargo build --release

run: ## Start the app
	cargo run --release

check: ## Check the format, the code, the tests, the dependencies, and their licenses
	cargo fmt --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	cargo deny check
	scripts/licenses.sh

fix: ## Format the code, and fix what clippy can fix
	cargo clippy --workspace --all-targets --fix --allow-dirty --allow-staged
	cargo fmt

bundle: ## Build Midmari.app for macOS
	scripts/bundle.sh

app: bundle ## Build Midmari.app, and open it
	open target/release/bundle/osx/Midmari.app

installer: ## Build Midmari.dmg for other Macs
	scripts/installer.sh

package: ## Build the packages and the AppImage, on Linux
	scripts/package.sh

windows: ## Build Midmari-Setup.exe, the installer for Windows
	scripts/windows.sh

android: ## Build Midmari.apk for Android
	scripts/android.sh

phone: ## Build the app for Android, and open it on the connected phone
	scripts/android.sh run

ios: ## Build Midmari.app for an iPhone, on a Mac
	scripts/ios.sh

iphone: ## Build the app for an iPhone, and open it on the connected one
	scripts/ios.sh run

measure: ## Measure CPU time and memory, on a computer that does nothing else
	cargo build --release --example probe
	scripts/measure.sh
