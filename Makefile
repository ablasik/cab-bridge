# The commands of every day. They only start `cargo tool`, which also works where there is no make, as on Windows.
.DEFAULT_GOAL := help

# Your own choices, for this checkout only: Makefile.local with lines such as PICO_DIR = /opt/pico. The environment and
# `make firmware PICO_DIR=/opt/pico` do the same.
-include Makefile.local

# Where the Pico SDK and the compiler are installed: the folders of the Pico extension of VS Code, so both share them. Who
# has them elsewhere names their folders instead.
PICO_DIR ?= $(HOME)/.pico-sdk
PICO_SDK_PATH ?= $(PICO_DIR)/sdk/$(SDK)
PICO_TOOLCHAIN_PATH ?= $(PICO_DIR)/toolchain/$(subst .,_,$(COMPILER))
export PICO_SDK_PATH PICO_TOOLCHAIN_PATH

# The versions stand in the tool that builds with them.
version = $(shell sed -n 's/^pub const $(1): &str = "\(.*\)";/\1/p' crates/tools/src/firmware.rs)
SDK := $(call version,SDK)
COMPILER := $(call version,COMPILER)
RELEASE := $(subst Rel,rel,$(COMPILER))
SDK_URL ?= https://github.com/raspberrypi/pico-sdk
COMPILER_URL ?= https://gitlab.arm.com/api/v4/projects/tooling%2Fgnu-toolchains-for-arm/packages/generic/gnu-toolchain/$(RELEASE)
# The package of the compiler for this system, and its checksum. A new version needs new ones.
# Git Bash calls itself MINGW64_NT with the version of Windows behind it.
HOST := $(shell uname -sm | sed 's/^M[IS][A-Z0-9]*_NT[^ ]*/Windows/; s/ /-/')
PACKAGE_Darwin-arm64 := darwin-arm64
SHA256_Darwin-arm64 := 1660cffd8c92f8d57b3f04149c80604a3b5825c7cefa998f2f346a4d599ed29a
PACKAGE_Linux-x86_64 := x86_64
SHA256_Linux-x86_64 := 1d5335acd8f4174f7bade99840a136b6996e5c6156147d41356939dc4d13c2d2
PACKAGE_Linux-aarch64 := aarch64
SHA256_Linux-aarch64 := c31a799867bd47b532e24d3d330ca12f61799343e1140a0ab522f03847cc30e2
PACKAGE_Windows-x86_64 := mingw-w64-x86_64
SHA256_Windows-x86_64 := 0e6e7ee43b38a3a108c4afd37b0418d28688e5b85a79b6b0bde60154717087a1
FORM := $(if $(filter Windows-%,$(HOST)),zip,tar.xz)

.PHONY: help all app check test lint sdk firmware desk page format licenses tables package clean

help: ## this list
	@awk -F ':.*## ' '/^[a-z]+:.*## / { printf "  make %-10s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

all: check firmware desk ## everything there is to check, and both images

app: ## starts the app
	cargo run --release -p cab-bridge-app

check: ## format, lints, dependencies, licence list, all tests
	cargo tool check

test: ## the firmware, with a simulated desk
	cargo test --locked -p cab-bridge-firmware -p cab-bridge-simulator

lint: ## format and Clippy
	cargo fmt --all -- --check
	cargo tool format --check
	cargo clippy --locked --workspace --all-targets

format: ## code and documents
	cargo fmt --all
	cargo tool format

# Each folder gets its name when it is complete. After a break the next call goes on.
sdk: ## installs the Pico SDK and the compiler into PICO_DIR, if they are not there
	@set -e; to="$(PICO_SDK_PATH)"; if [ ! -e "$$to" ]; then \
	  echo "Pico SDK $(SDK) -> $$to"; mkdir -p "$$to.part"; cd "$$to.part"; \
	  git init --quiet; \
	  git fetch --quiet --depth 1 "$(SDK_URL)" "refs/tags/$(SDK)"; \
	  git checkout --quiet FETCH_HEAD; \
	  git submodule --quiet update --init --depth 1 lib/cyw43-driver lib/lwip lib/tinyusb; \
	  cd ..; mv "$$to.part" "$$to"; fi
	@set -e; to="$(PICO_TOOLCHAIN_PATH)"; if [ ! -e "$$to" ]; then \
	  name="$(PACKAGE_$(HOST))"; \
	  [ -n "$$name" ] || { echo "Arm has no compiler $(COMPILER) for $(HOST): set PICO_TOOLCHAIN_PATH"; exit 1; }; \
	  echo "Arm GNU Toolchain $(COMPILER) -> $$to"; mkdir -p "$$to.part"; \
	  echo "$(SHA256_$(HOST))  $$to.$(FORM)" | shasum -a 256 --check --status 2>/dev/null || \
	    curl -fL --progress-bar -o "$$to.$(FORM)" "$(COMPILER_URL)/arm-gnu-toolchain-$(RELEASE)-$$name-arm-none-eabi.$(FORM)"; \
	  echo "$(SHA256_$(HOST))  $$to.$(FORM)" | shasum -a 256 --check; \
	  if [ $(FORM) = zip ]; then unzip -qo "$$to.zip" -d "$$to.part"; else tar -xf "$$to.tar.xz" -C "$$to.part"; fi; \
	  if [ -d "$$to.part/bin" ]; then mv "$$to.part" "$$to"; else mv "$$to.part"/* "$$to"; rmdir "$$to.part"; fi; fi

firmware: sdk ## images for the Pico 2 and the Pico 2 W, into build/firmware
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
