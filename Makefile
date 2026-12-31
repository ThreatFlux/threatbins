RUST_STABLE := 1.101.0
MSRV := 1.98.0
CARGO_BUILD_JOBS ?= 2
export CARGO_BUILD_JOBS
MANIFESTS := office-sdk/Cargo.toml api-test/Cargo.toml
PPTX_INTEROP_OUTPUT ?= office-sdk/target/pptx-interop

.PHONY: ci fmt-check lint check test docs audit msrv-check
ci: fmt-check lint check test docs audit msrv-check

# Optional development tool; CI runs it after the Rust gates. The Rust SDK and
# consuming applications do not require a .NET runtime.
.PHONY: validate-pptx
validate-pptx:
	cargo +$(RUST_STABLE) run --manifest-path office-sdk/Cargo.toml --example report_render --all-features --locked -- office-sdk/tests/fixtures/executive-report.json $(PPTX_INTEROP_OUTPUT)
	cargo +$(RUST_STABLE) run --manifest-path office-sdk/Cargo.toml --example report_render --all-features --locked -- office-sdk/tests/fixtures/navigation-report.json $(PPTX_INTEROP_OUTPUT)/navigation
	cargo +$(RUST_STABLE) run --manifest-path office-sdk/Cargo.toml --example report_render --all-features --locked -- office-sdk/tests/fixtures/section-first-report.json $(PPTX_INTEROP_OUTPUT)/section-first section_first_v1
	cargo +$(RUST_STABLE) run --manifest-path office-sdk/Cargo.toml --example report_render --all-features --locked -- office-sdk/tests/fixtures/dense-section-first-report.json $(PPTX_INTEROP_OUTPUT)/section-first-dense section_first_v1
	cd tools/pptx-validation && dotnet restore --locked-mode
	cd tools/pptx-validation && dotnet run --configuration Release --no-restore -- "$(abspath $(PPTX_INTEROP_OUTPUT))/report.pptx" "$(abspath $(PPTX_INTEROP_OUTPUT))/navigation/report.pptx" "$(abspath $(PPTX_INTEROP_OUTPUT))/section-first/report.pptx" "$(abspath $(PPTX_INTEROP_OUTPUT))/section-first-dense/report.pptx"

fmt-check:
	@set -eu; for manifest in $(MANIFESTS); do cargo +$(RUST_STABLE) fmt --manifest-path $$manifest --all -- --check; done

lint:
	@set -eu; for manifest in $(MANIFESTS); do cargo +$(RUST_STABLE) clippy --manifest-path $$manifest --all-targets --all-features --locked; done

check:
	@set -eu; for manifest in $(MANIFESTS); do cargo +$(RUST_STABLE) check --manifest-path $$manifest --all-targets --all-features --locked; done

test:
	@set -eu; for manifest in $(MANIFESTS); do cargo +$(RUST_STABLE) test --manifest-path $$manifest --all-targets --all-features --locked; done
	# api-test is binary-only; Cargo's --doc requires a library target.
	cargo +$(RUST_STABLE) test --manifest-path office-sdk/Cargo.toml --doc --all-features --locked

docs:
	cargo +$(RUST_STABLE) doc --manifest-path office-sdk/Cargo.toml --no-deps --all-features --locked

# The unmaintained warning for paste (RUSTSEC-2024-0436) comes from image's AVIF
# encoder (rav1e). It lists no vulnerability, and cargo audit does not fail on it.
audit:
	@set -eu; for manifest in $(MANIFESTS); do cargo audit --file $$(dirname $$manifest)/Cargo.lock; done

msrv-check:
	@set -eu; for manifest in $(MANIFESTS); do CARGO_TARGET_DIR=$$(dirname $$manifest)/target/msrv cargo +$(MSRV) check --manifest-path $$manifest --all-targets --all-features --locked; done

# Optional narrower checks for dependency work. CI always runs the full gate
# above, including every example and integration test.
.PHONY: ci-focused check-focused test-focused msrv-focused
ci-focused: fmt-check check-focused test-focused docs audit msrv-focused

check-focused:
	cargo +$(RUST_STABLE) check --manifest-path office-sdk/Cargo.toml --lib --bins --all-features --locked
	cargo +$(RUST_STABLE) check --manifest-path api-test/Cargo.toml --all-targets --all-features --locked

test-focused:
	cargo +$(RUST_STABLE) test --manifest-path office-sdk/Cargo.toml --lib --bins --all-features --locked
	cargo +$(RUST_STABLE) test --manifest-path office-sdk/Cargo.toml --test dependency_regressions --all-features --locked
	cargo +$(RUST_STABLE) test --manifest-path office-sdk/Cargo.toml --doc --all-features --locked
	cargo +$(RUST_STABLE) test --manifest-path api-test/Cargo.toml --all-targets --all-features --locked

msrv-focused:
	CARGO_TARGET_DIR=office-sdk/target/msrv cargo +$(MSRV) check --manifest-path office-sdk/Cargo.toml --lib --bins --test dependency_regressions --all-features --locked
	CARGO_TARGET_DIR=api-test/target/msrv cargo +$(MSRV) check --manifest-path api-test/Cargo.toml --all-targets --all-features --locked
