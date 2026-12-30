# The commands of every day. They only start `cargo tool`, which also works where there is no make, as on Windows.
.DEFAULT_GOAL := help
.PHONY: help all app check test lint firmware desk page licenses tables package clean

help: ## this list
	@awk -F ':.*## ' '/^[a-z]+:.*## / { printf "  make %-10s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

all: check firmware desk ## everything there is to check, and both images

app: ## starts the app
	cargo run --release -p dragon-bridge-app

check: ## format, lints, dependencies, licence list, all tests
	cargo tool check

test: ## the firmware, with a simulated desk
	cargo test --locked -p dragon-bridge-firmware -p dragon-bridge-simulator

lint: ## format and Clippy
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets

firmware: ## images for the Pico 2 and the Pico 2 W, into build/firmware
	cargo tool firmware --lint

desk: ## firmware, app logic and a fake game together, NAME=buzzer for one scenario
	cargo tool virtual-desk $(NAME)

page: ## settings page of a simulated desk, SCENE=fresh, good, faults or panel
	cargo tool settings-page $(SCENE)

licenses: ## after a change of a dependency
	cargo tool licenses

tables: ## docs/tables.json from the boards, the model and the firmware
	cargo tool tables

package: ## installer for this system, into build/package
	cargo tool package

clean: ## deletes the images and their work files
	rm -rf build/firmware build/firmware-work build/virtual-desk
