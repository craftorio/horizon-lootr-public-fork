# Checks of this mod (Craftorio fork). The native build of the client is craftorio-launcher's
# scripts/horizon-native-client.sh; the server engine's build is craftorio/horizon-server's.
export RUSTUP_TOOLCHAIN ?= 1.99.1
export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO ?= $(HOME)/.cargo/bin/cargo

.PHONY: check spec

check:
	scripts/max-lines.sh
	$(CARGO) fmt --check
	$(CARGO) clippy --all-targets -- -D warnings
	$(CARGO) test

spec:
	openspec validate --all --strict
