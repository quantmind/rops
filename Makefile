.PHONY: help
help:				## Show this help message
	@echo ======================================================================================
	@echo rOps
	@echo ======================================================================================
	@fgrep -h "##" $(MAKEFILE_LIST) | fgrep -v fgrep | sed -e 's/\\$$//' | sed -e 's/##//'
	@echo ======================================================================================

.PHONY: docs
docs:				## Build the documentation site in site/dist
	@npm --prefix site ci
	@npm --prefix site run build

.PHONY: docs-reference
docs-reference:			## Update the command reference of the documentation site
	@UPDATE_REFERENCE=1 cargo test command_reference

.PHONY: docs-serve
docs-serve:			## Serve the documentation site with auto-reload
	@npm --prefix site install
	@npm --prefix site run dev

.PHONY: lint
lint:				## Run linters and fix issues
	@./dev/lint-rs fix

.PHONY: lint-check
lint-check:			## Run linters
	@./dev/lint-rs

.PHONY: release
release:			## Tag current version (from Cargo.toml) and push
	$(eval VERSION := $(shell grep '^version' Cargo.toml | head -1 | sed 's/version = "\(.*\)"/\1/'))
	@read -p "Tagging with v$(VERSION), are you sure? [Y/n] " ans; \
	ans=$${ans:-Y}; \
	if [ "$$ans" = "Y" ] || [ "$$ans" = "y" ]; then \
		git tag -a v$(VERSION) -m "v$(VERSION)" && git push origin v$(VERSION); \
	else \
		echo "Aborted."; \
	fi
