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
HOST := $(shell uname -sm | tr ' ' -)
PACKAGE_Darwin-arm64 := darwin-arm64
SHA256_Darwin-arm64 := 1660cffd8c92f8d57b3f04149c80604a3b5825c7cefa998f2f346a4d599ed29a
PACKAGE_Linux-x86_64 := x86_64
SHA256_Linux-x86_64 := 1d5335acd8f4174f7bade99840a136b6996e5c6156147d41356939dc4d13c2d2
PACKAGE_Linux-aarch64 := aarch64
SHA256_Linux-aarch64 := c31a799867bd47b532e24d3d330ca12f61799343e1140a0ab522f03847cc30e2

.PHONY: help all app check test lint sdk firmware desk page licenses tables package clean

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
	  echo "$(SHA256_$(HOST))  $$to.tar.xz" | shasum -a 256 --check --status 2>/dev/null || \
	    curl -fL --progress-bar -o "$$to.tar.xz" "$(COMPILER_URL)/arm-gnu-toolchain-$(RELEASE)-$$name-arm-none-eabi.tar.xz"; \
	  echo "$(SHA256_$(HOST))  $$to.tar.xz" | shasum -a 256 --check; \
	  tar -xf "$$to.tar.xz" --strip-components 1 -C "$$to.part"; \
	  mv "$$to.part" "$$to"; fi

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
