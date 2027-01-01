# Keep Make from regenerating vendored release files via its built-in .y.c rule.
.SUFFIXES:

.PHONY: all rust core test check-core integration demo check check-docs
OUT := $(if $(CARGO_TARGET_DIR),$(abspath $(CARGO_TARGET_DIR)),$(CURDIR)/target)
CORE := $(OUT)/core/tmux
CORE_INPUTS := $(wildcard vendor/tmux/* vendor/tmux/compat/* vendor/tmux/etc/*)
export PATH := $(OUT)/core:$(PATH)
export CARGO_NET_OFFLINE := true

all: rust
core: $(CORE)

$(CORE): scripts/build-core.sh $(CORE_INPUTS)
	bash scripts/build-core.sh

rust: core
	bash scripts/build-release.sh

test: core
	cargo test --locked --offline
	cargo build --locked --offline
	$(MAKE) integration KOVAN_BIN="$(OUT)/debug/kovan"

KOVAN_BIN ?= $(OUT)/debug/kovan

integration: core
	python3 -IB tests/insert_growth.py "$(CORE)"
	bash tests/assertions.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/macos_target.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/doctor.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/doctor-path.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/companion.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/turn.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/update.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/update_desk.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/temp-growth.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/smoke.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/start.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/report.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/hook.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/join.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/timeline.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/question.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/same_folder.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/snapshot.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/follow.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/behind_shell.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/screens.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/wire.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/cut_answers.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/slow_server.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/window_sidebar.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/moved_sidebar.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/open_all.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/lonely_sidebar.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/printed.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/bell.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/prompt.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/snapshot_operator.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/views.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/long_lines.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/find.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/pane_name.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/far_shell.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/terminal_gone.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/plain_tmux.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/move-recovery.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/review_open.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/last_layout.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/experience.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/demo.py
	python3 tests/iterm2-desk.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/desk.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/desk.sh operator
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/desk_grant.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/desk_clients.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/last_keys.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/readonly.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/workflow.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/workspace.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/auto_checkpoint.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/unsaved.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/cut_save.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/resume_offer.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/resume_codex.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/kept.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/kept_closed.sh
	bash tests/own_server.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/kept_connection.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/kept_desk.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/own-window.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 -IB tests/fresh_busy.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/slow_keys.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/paste_behind.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/unread_view.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/half_picture.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/sizes.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 -IB tests/look.py "$(CORE)"
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/server_stands.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/history_input.sh
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/answer.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 -IB tests/say.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 -IB tests/say_far.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/past.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 -IB tests/person.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 -IB tests/person_agent.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/copies.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/beside.py
	KOVAN_BIN="$(KOVAN_BIN)" python3 tests/links.py
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/launch.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/folder_names.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/launch_shared.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/launch_wait.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/launch_name.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/of_a_session.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/settings.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/settings_screen.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/home_offers.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/sidebar_race.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/flow.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/flow_claims.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/machines.sh
	KOVAN_BIN="$(KOVAN_BIN)" bash tests/install.sh

check-core: rust
	cargo test --locked --offline
	$(MAKE) integration KOVAN_BIN="$(OUT)/release/kovan"

check: core check-vendor check-docs
	cargo fmt --all --check
	cargo clippy --offline --locked --all-targets -- -D warnings
	$(MAKE) check-core
	bash tests/source-path.sh
	bash tests/signature.sh
	bash tests/one-command.sh
	bash tests/core-links.sh
	$(MAKE) check-source

# Before a pin of install.sh moves, and before a release: the ways from source, whole, as a person takes them.
.PHONY: check-source
check-source:
	@test -f "$(TMUX_ARCHIVE)" || { echo 'check-source needs TMUX_ARCHIVE=/path/to/tmux-3.8a.tar.gz. Without it nothing is tested.' >&2; exit 1; }
	bash tests/from-source.sh pinned
	bash tests/from-source.sh command
	bash tests/from-source.sh checkout

PREFIX ?= $(HOME)/.local
.PHONY: install
install: rust
	bash scripts/install.sh "$(OUT)/release/kovan" "$(PREFIX)"

.PHONY: package deb check-package check-deb
package deb: check-vendor rust
	python3 -IB scripts/package.py "$(OUT)" $@

check-package: package
	bash tests/package.sh "$(OUT)"

check-deb: package deb
	bash tests/package.sh "$(OUT)" deb

.PHONY: dmg
dmg: package
	bash scripts/dmg.sh "$(OUT)"

.PHONY: distribution
distribution:
	python3 -IB scripts/distribute.py "$(OUT)/dist" "$(OUT)/distribution"

# The signed release from end to end, with made-up files and keys. Needs no build.
.PHONY: check-signature
check-signature:
	bash tests/signature.sh

demo: rust
	"$(OUT)/release/kovan" demo

# Links, counts, and the knowledge graph against the program itself. No build, no network.
check-docs:
	python3 -IB scripts/check-docs.py
	python3 -IB scripts/docs-graph.py --check

.PHONY: check-vendor
check-vendor:
	bash scripts/check-vendor.sh
