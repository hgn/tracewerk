# Standard entry point for building and testing Tracewerk.

CARGO ?= cargo
PYTHON ?= python3
MANIFEST := implementation/Cargo.toml
BIN := implementation/target/release/tracewerk

.DEFAULT_GOAL := all
.DELETE_ON_ERROR:
.PHONY: all build lint fmt test test-unit test-component test-scenarios clean distclean help

all: build

build:
	$(CARGO) build --manifest-path $(MANIFEST) --release --bin tracewerk

lint:
	$(CARGO) fmt --manifest-path $(MANIFEST) --all -- --check
	$(CARGO) clippy --manifest-path $(MANIFEST) --workspace --all-targets -- -D warnings

fmt:
	$(CARGO) fmt --manifest-path $(MANIFEST) --all

test: test-unit test-component test-scenarios

test-unit:
	$(CARGO) test --manifest-path $(MANIFEST) --workspace -q

test-component: build
	$(PYTHON) -m unittest discover -s tests/component -v

test-scenarios: build
	@if [ -f tests/scenarios/run-scenarios.py ]; then \
		TRACEWERK_BIN=$(abspath $(BIN)) $(PYTHON) tests/scenarios/run-scenarios.py; \
	else \
		echo "test-scenarios: no scenarios yet (tests/scenarios/run-scenarios.py missing)" >&2; \
	fi

clean:
	$(CARGO) clean --manifest-path $(MANIFEST)

distclean: clean
	find tests -type d -name __pycache__ -prune -exec rm -rf {} +

help:
	@echo "Targets:"
	@echo "  all              build the release binary (default)"
	@echo "  build            cargo build --release of the tracewerk binary"
	@echo "  lint             rustfmt check and clippy with warnings as errors"
	@echo "  fmt              format the Rust workspace"
	@echo "  test             unit, component and scenario tests"
	@echo "  test-unit        cargo test of the workspace"
	@echo "  test-component   black-box component tests in tests/component"
	@echo "  test-scenarios   fictive company scenarios in tests/scenarios"
	@echo "  clean            remove build output"
	@echo "  distclean        clean plus Python caches"
