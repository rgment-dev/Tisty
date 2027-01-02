#!/usr/bin/env python3
"""Unit tests for scripts/ci_scope.py."""

from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ci_scope


class ClassifyTest(unittest.TestCase):
    def test_pure_markdown_only_runs_markdown(self) -> None:
        scope, unclassified = ci_scope.classify(["README.md", "docs/RELEASING.md"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["markdown"])
        for flag in ci_scope.FLAGS:
            if flag != "markdown":
                self.assertFalse(scope[flag], f"unexpected {flag}=True for pure markdown")

    def test_the_gauge_and_what_it_measures_run_the_pace_gate(self) -> None:
        for path in (
            "crates/tisty-gauge/src/sow.rs",
            "crates/tisty-gauge/budgets.json",
            "crates/tisty-core/src/store.rs",
            "crates/tisty-session/src/photo.rs",
            "app/src/marking.tsx",
            "app/scripts/engines-tick.mjs",
            "app/scripts/engines/board.tsx",
        ):
            scope, unclassified = ci_scope.classify([path], "pull_request")
            self.assertEqual(unclassified, [], path)
            self.assertTrue(scope["pace"], path)

    def test_the_guide_alone_skips_the_pace_gate(self) -> None:
        scope, _ = ci_scope.classify(["app/src-tauri/resources/guide/en/guide.md"], "pull_request")
        self.assertFalse(scope["pace"])

    def test_installer_size_check_runs_the_installer_job(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["scripts/installer-size.mjs", "scripts/installer-size.test.mjs"], "pull_request"
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["installer"])

    def test_installer_officials_check_runs_the_installer_job(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["scripts/installer-officials.mjs", "scripts/installer-officials.test.mjs"],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["installer"])

    def test_the_table_of_a_shared_library_runs_the_window_that_builds_it(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["crates/tisty-plugin/src/libraries/mermaid@13.sha256"], "pull_request"
        )
        self.assertEqual(unclassified, [])
        for job in ("rust", "rust_os", "window", "engines"):
            self.assertTrue(scope[job], job)

    def test_what_writes_the_shared_libraries_runs_the_window_and_no_rust(self) -> None:
        scope, unclassified = ci_scope.classify(["app/scripts/libraries.mjs", "app/scripts/sharedLibraries.ts"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["window"])
        self.assertFalse(scope["rust"])

    def test_the_officials_build_step_runs_installer_and_rust_os(self) -> None:
        scope, unclassified = ci_scope.classify(["app/src-tauri/build/officials.rs"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["installer"])
        self.assertTrue(scope["rust_os"])

    def test_guide_markdown_runs_markdown_and_guide_static_only(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["app/src-tauri/resources/guide/en/guide.md"], "pull_request"
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["markdown"])
        self.assertTrue(scope["guide_static"])
        self.assertFalse(scope["guide_journey"])
        self.assertFalse(scope["rust"])
        self.assertFalse(scope["window"])
        self.assertFalse(scope["engines"])
        self.assertFalse(scope["installer"])

    def test_the_plugin_guide_draws_and_lints_without_the_app(self) -> None:
        for path in ("docs/plugins/es/permisos.md", "app/scripts/plugin-guide.mjs", "docs/plugins/guide.json", "assets/screens/plugins/en-open-tasks.png"):
            scope, unclassified = ci_scope.classify([path], "pull_request")
            self.assertEqual(unclassified, [])
            self.assertTrue(scope["guide_static"], path)
            self.assertEqual(scope["markdown"], path.endswith(".md"))
            self.assertFalse(scope["rust"], path)
            self.assertFalse(scope["window"], path)

    def test_where_the_plugin_contract_is_written_runs_the_guide_that_tells_it(self) -> None:
        for path, told in (
            ("crates/tisty-plugin/src/calls/history/told.rs", True),
            ("crates/tisty-plugin/src/calls.rs", True),
            ("crates/tisty-plugin/src/going/next.rs", True),
            ("crates/tisty-plugin/src/family/making.rs", True),
            ("crates/tisty-plugin/src/calls/contract_test.rs", False),
            ("crates/tisty-plugin/src/install.rs", False),
        ):
            scope, unclassified = ci_scope.classify([path], "pull_request")
            self.assertEqual(unclassified, [], path)
            self.assertEqual(scope["guide_static"], told, path)
            self.assertTrue(scope["rust"], path)
        self.assertTrue(self.own("crates/tisty-plugin/src/calls/history.rs")["guide_static"])

    def test_news_json_runs_news_data_only_without_os_or_installer(self) -> None:
        for event in ("pull_request", "push"):
            scope, unclassified = ci_scope.classify(
                ["app/src/news.json", "docs/RELEASING.md", "app/src-tauri/resources/guide/es/guia.md"],
                event,
            )
            self.assertEqual(unclassified, [])
            self.assertTrue(scope["news_data"])
            self.assertTrue(scope["markdown"])
            self.assertTrue(scope["guide_static"])
            self.assertFalse(scope["rust"])
            self.assertFalse(scope["rust_os"])
            self.assertFalse(scope["window"])
            self.assertFalse(scope["engines"])
            self.assertFalse(scope["window_native"])
            self.assertFalse(scope["installer"])

    def test_locales_json_feeds_crates_and_window_so_it_runs_os_native_and_installer(self) -> None:
        scope, unclassified = ci_scope.classify(["locales/es/app.json"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["locales_data"])
        self.assertTrue(scope["guide_static"])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_os"])
        self.assertTrue(scope["window"])
        self.assertTrue(scope["engines"])
        self.assertTrue(scope["window_native"])
        self.assertTrue(scope["installer"])

    def test_the_ideas_sheet_runs_the_crates_that_read_it(self) -> None:
        scope, unclassified = ci_scope.classify(["fixtures/ideas/sheet.md"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertFalse(scope["window"])

    def test_the_sample_officials_run_the_crates_and_the_window_that_test_with_them(self) -> None:
        scope, unclassified = ci_scope.classify(["fixtures/officials/diary/manifest.json"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_os"])
        self.assertTrue(scope["window"])

    def test_isolated_crate_promotes_to_os_matrix_and_installer_on_every_event(self) -> None:
        for crate in ("tisty-nl", "tisty-locales", "tisty-plugin"):
            for event in ("pull_request", "push"):
                scope, unclassified = ci_scope.classify([f"crates/{crate}/src/lib.rs"], event)
                self.assertEqual(unclassified, [])
                self.assertTrue(scope["rust"], (crate, event))
                self.assertTrue(scope["rust_fmt"], (crate, event))
                self.assertTrue(scope["rust_os"], (crate, event))
                self.assertTrue(scope["installer"], (crate, event))
                self.assertFalse(scope["window"], (crate, event))

    def test_core_crate_runs_os_matrix_journey_and_installer_on_pr(self) -> None:
        scope, unclassified = ci_scope.classify(["crates/tisty-core/src/lib.rs"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_fmt"])
        self.assertTrue(scope["rust_os"])
        self.assertTrue(scope["guide_journey"])
        self.assertTrue(scope["installer"])
        self.assertFalse(scope["window"])

    def test_tauri_host_triggers_installer_and_native(self) -> None:
        scope, unclassified = ci_scope.classify(["app/src-tauri/tauri.conf.json"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_os"])
        self.assertTrue(scope["installer"])
        self.assertTrue(scope["window"])
        self.assertTrue(scope["engines"])
        self.assertTrue(scope["window_native"])

    def test_phone_shell_runs_rust_without_the_window(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["app/mobile/src-tauri/src/lib.rs", "app/mobile/debug/debug.js"], "pull_request"
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_fmt"])
        self.assertFalse(scope["window"])

    def test_ios_tauri_config_runs_the_ios_and_android_crate_checks_without_the_window(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["app/mobile/src-tauri/tauri.ios.conf.json"], "pull_request"
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_fmt"])
        self.assertFalse(scope["window"])

    def test_phone_and_ios_platform_files_run_rust_and_the_os_matrix(self) -> None:
        scope, unclassified = ci_scope.classify(
            [
                "crates/tisty-platform/src/ios/facts.rs",
                "crates/tisty-platform/src/phone/identity.rs",
                "crates/tisty-carrier/src/platform/ios/mod.rs",
            ],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_os"])

    def test_phone_reminders_run_rust_and_their_manifest_the_notices(self) -> None:
        scope, unclassified = ci_scope.classify(
            [
                "app/mobile/reminders/Cargo.toml",
                "app/mobile/reminders/android/src/main/java/dev/rgdevment/tisty/reminders/Alarms.kt",
                "app/mobile/reminders/ios/Package.swift",
                "app/mobile/reminders/ios/Sources/TistyReminders/RemindersPlugin.swift",
            ],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["deps_rust"])
        self.assertTrue(scope["notices"])
        self.assertFalse(scope["window"])

    def test_phone_keystore_runs_rust_and_its_manifest_the_notices(self) -> None:
        scope, unclassified = ci_scope.classify(
            [
                "app/mobile/keystore/ios/Sources/TistyKeystore/KeystorePlugin.swift",
                "app/mobile/keystore/src/lib.rs",
            ],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_fmt"])
        self.assertFalse(scope["window"])
        scope, unclassified = ci_scope.classify(["app/mobile/keystore/Cargo.toml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["rust_fmt"])
        self.assertTrue(scope["deps_rust"])
        self.assertTrue(scope["notices"])
        self.assertFalse(scope["window"])

    def test_the_count_of_calls_to_the_core_runs_the_window_without_rust(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["app/scripts/layers-apart.mjs", "app/scripts/layers-apart.test.mjs"],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["window"])
        self.assertFalse(scope["rust"])

    def test_the_count_of_core_layers_runs_with_the_rust_format_alone(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["app/scripts/core-layers.mjs", "app/scripts/core-layers.test.mjs"],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust_fmt"])
        self.assertFalse(scope["rust"])
        self.assertFalse(scope["window"])

    def test_the_count_of_the_mcp_folders_runs_with_the_rust_format_alone(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["app/scripts/mcp-folders.mjs", "app/scripts/mcp-folders.test.mjs"],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust_fmt"])
        self.assertFalse(scope["rust"])
        self.assertFalse(scope["window"])

    def test_each_side_of_the_plugin_folders_runs_only_the_job_that_counts_it(self) -> None:
        for name, rust_fmt, window in (
            ("plugin-folders", True, True),
            ("plugin-folders-rust", True, False),
            ("plugin-folders-window", False, True),
        ):
            paths = [f"app/scripts/{name}.mjs", f"app/scripts/{name}.test.mjs"]
            scope, unclassified = ci_scope.classify(paths, "pull_request")
            self.assertEqual(unclassified, [])
            self.assertEqual((scope["rust_fmt"], scope["window"], scope["rust"]), (rust_fmt, window, False), name)

    def test_the_flags_file_runs_rust_and_the_window(self) -> None:
        scope, unclassified = ci_scope.classify(["features.toml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["window"])
        self.assertTrue(scope["rust"])

    def test_the_public_api_types_run_the_window_without_rust(self) -> None:
        scope, unclassified = ci_scope.classify(["packages/tisty-api/src/index.ts"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["window"])
        self.assertFalse(scope["rust"])

    def test_the_plugins_apart_check_runs_the_window_without_rust(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["app/scripts/plugins-apart.mjs", "app/scripts/plugins-apart.test.mjs"],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["window"])
        self.assertFalse(scope["rust"])

    def test_phone_window_runs_the_window_without_rust(self) -> None:
        scope, unclassified = ci_scope.classify(
            [
                "app/mobile/index.html",
                "app/mobile/main.tsx",
                "app/mobile/vite.config.ts",
                "app/mobile/src/App.tsx",
                "app/mobile/src/tests/today.test.tsx",
            ],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["window"])
        self.assertFalse(scope["rust"])
        self.assertFalse(scope["rust_fmt"])

    def test_npm_lockfile_runs_engines_native_notices_and_installer_on_pr(self) -> None:
        scope, unclassified = ci_scope.classify(["pnpm-lock.yaml", "pnpm-workspace.yaml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["deps_npm"])
        self.assertTrue(scope["notices"])
        self.assertTrue(scope["window"])
        self.assertTrue(scope["engines"])
        self.assertTrue(scope["markdown"])
        self.assertTrue(scope["window_native"])
        self.assertTrue(scope["installer"])
        self.assertFalse(scope["rust"])

    def test_compile_embedded_markdown_triggers_rust_and_guide(self) -> None:
        ref_scope, unclassified = ci_scope.classify(
            ["crates/tisty-markdown/reference/en.md"], "pull_request"
        )
        self.assertEqual(unclassified, [])
        self.assertTrue(ref_scope["markdown"])
        self.assertTrue(ref_scope["rust"])
        self.assertTrue(ref_scope["engines"])
        self.assertTrue(ref_scope["window_native"])
        self.assertTrue(ref_scope["guide_static"])

        help_scope, unclassified = ci_scope.classify(["docs/help/_Sidebar.md"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(help_scope["markdown"])
        self.assertTrue(help_scope["rust"])
        self.assertTrue(help_scope["rust_os"])
        self.assertTrue(help_scope["installer"])

    def test_cargo_lock_triggers_engines_for_placing_example(self) -> None:
        scope, unclassified = ci_scope.classify(["Cargo.lock"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["rust"])
        self.assertTrue(scope["engines"])
        self.assertTrue(scope["deps_rust"])

    def test_css_and_editor_trigger_window_native(self) -> None:
        for path in ("app/src/index.css", "packages/tisty-editor/src/read.ts", "packages/tisty-sheet/src/page.css"):
            scope, unclassified = ci_scope.classify([path], "pull_request")
            self.assertEqual(unclassified, [])
            self.assertTrue(scope["window"], path)
            self.assertTrue(scope["engines"], path)
            self.assertTrue(scope["window_native"], path)

    def test_pure_js_logic_runs_window_native_and_installer_on_every_event(self) -> None:
        for event in ("pull_request", "push"):
            scope, unclassified = ci_scope.classify(["app/src/state.ts"], event)
            self.assertEqual(unclassified, [])
            self.assertTrue(scope["window"], event)
            self.assertTrue(scope["engines"], event)
            self.assertTrue(scope["window_native"], event)
            self.assertTrue(scope["installer"], event)

    def test_non_ci_workflow_only_sets_workflows(self) -> None:
        scope, unclassified = ci_scope.classify([".github/workflows/release.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["workflows"])
        self.assertFalse(scope["rust"])
        self.assertFalse(scope["window"])

    def test_issue_first_workflow_only_sets_workflows(self) -> None:
        scope, unclassified = ci_scope.classify([".github/workflows/issue-first.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["workflows"])
        self.assertFalse(scope["rust"])
        self.assertFalse(scope["window"])

    def test_outside_sonar_workflow_only_sets_workflows(self) -> None:
        scope, unclassified = ci_scope.classify([".github/workflows/outside-sonar.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["workflows"])
        self.assertFalse(scope["rust"])

    def test_android_workflow_only_sets_workflows(self) -> None:
        scope, unclassified = ci_scope.classify([".github/workflows/android.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["workflows"])
        self.assertFalse(scope["rust"])

    def test_ci_workflow_escalates_all(self) -> None:
        scope, unclassified = ci_scope.classify([".github/workflows/ci.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertEqual(scope, ci_scope.full_scope())

    def test_gradle_action_escalates_all_as_the_other_build_actions_do(self) -> None:
        scope, unclassified = ci_scope.classify([".github/actions/gradle/action.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertEqual(scope, ci_scope.full_scope())

    def test_browsers_action_escalates_all_as_the_other_build_actions_do(self) -> None:
        scope, unclassified = ci_scope.classify([".github/actions/browsers/action.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertEqual(scope, ci_scope.full_scope())

    def test_unknown_path_escalates_conservatively(self) -> None:
        scope, unclassified = ci_scope.classify(["brand-new-dir/thing.xyz"], "pull_request")
        self.assertEqual(unclassified, ["brand-new-dir/thing.xyz"])
        self.assertEqual(scope, ci_scope.full_scope())

    def test_empty_paths_or_unknown_event_escalates(self) -> None:
        scope, _ = ci_scope.classify([], "push")
        self.assertEqual(scope, ci_scope.full_scope())
        scope2, _ = ci_scope.classify(["README.md"], "workflow_dispatch")
        self.assertEqual(scope2, ci_scope.full_scope())

    def test_what_the_plugin_template_is_made_of_runs_its_check(self) -> None:
        for path in (
            "scripts/feed-plugin-keys.mjs",
            "crates/tisty-carrier/src/cloud/policy.rs",
            "npm/create-plugin/template/manifest.json",
            "samples/plugins/task-board/src/view.ts",
            "scripts/check-samples.mjs",
            "scripts/plugin-contract.mjs",
            "scripts/contract-apart.mjs",
            "scripts/fixtures/openrpc/openrpc-1.3.json",
            "locales/es/app/plugins.json",
            "Cargo.toml",
            "crates/tisty-session/Cargo.toml",
            "app/src-tauri/Cargo.toml",
            "scripts/check-plugin.mjs",
            "scripts/plugin-kit.mjs",
            "scripts/plugin-away.mjs",
            "scripts/plugin-create.test.mjs",
            "npm/create-plugin/create.mjs",
            "biome.template.json",
            "scripts/community.mjs",
            "crates/tisty-plugin/src/bridge.rs",
            "packages/tisty-api/types.d.ts",
            "scripts/plugin-deps.test.mjs",
        ):
            scope, unclassified = ci_scope.classify([path], "pull_request")
            self.assertEqual(unclassified, [], path)
            self.assertTrue(scope["template"], path)

    def test_a_change_to_the_template_alone_runs_nothing_else(self) -> None:
        scope, unclassified = ci_scope.classify(["npm/create-plugin/template/src/index.ts"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertEqual(
            [flag for flag in ci_scope.FLAGS if scope[flag]],
            ["template"],
        )

    def test_a_change_to_a_sample_runs_only_its_check_and_its_prose(self) -> None:
        for path, flags in (
            ("samples/plugins/task-board/src/view.ts", ["template"]),
            ("samples/plugins/task-board/README.md", ["markdown", "template"]),
        ):
            scope, unclassified = ci_scope.classify([path], "pull_request")
            self.assertEqual(unclassified, [], path)
            self.assertEqual(sorted(flag for flag in ci_scope.FLAGS if scope[flag]), flags, path)

    def test_what_the_template_checks_with_runs_the_window_too(self) -> None:
        scope, unclassified = ci_scope.classify(["npm/create-plugin/template/sdk/deps.mjs"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["template"])
        self.assertTrue(scope["window"])

    def test_the_workflow_the_template_ships_is_checked_as_a_workflow_too(self) -> None:
        scope, unclassified = ci_scope.classify(["npm/create-plugin/template/.github/workflows/check.yml"], "pull_request")
        self.assertEqual(unclassified, [])
        self.assertTrue(scope["template"])
        self.assertTrue(scope["workflows"])
        other, _ = ci_scope.classify(["npm/create-plugin/template/manifest.json"], "pull_request")
        self.assertFalse(other["workflows"])

    def test_a_proposed_plugin_is_only_data_and_runs_nothing(self) -> None:
        scope, unclassified = ci_scope.classify(
            ["community-plugins/ana/chess-board/manifest.json", "community-plugins/ana/chess-board/source.json"],
            "pull_request",
        )
        self.assertEqual(unclassified, [])
        self.assertEqual([flag for flag in ci_scope.FLAGS if scope[flag]], [])

    def test_anything_else_beside_a_proposed_plugin_runs_everything(self) -> None:
        _, unclassified = ci_scope.classify(["community-plugins/ana/chess-board/build.mjs"], "pull_request")
        self.assertEqual(unclassified, ["community-plugins/ana/chess-board/build.mjs"])

    def test_an_unrelated_path_does_not_run_the_template_check(self) -> None:
        scope, _ = ci_scope.classify(["app/src/marking.tsx"], "pull_request")
        self.assertFalse(scope["template"])

    def own(self, *paths: str) -> dict[str, bool]:
        scope, unclassified = ci_scope.classify(list(paths), "pull_request")
        self.assertEqual(unclassified, [])
        return ci_scope.for_an_own_pull_request(scope, list(paths))

    def test_an_own_pull_request_leaves_to_main_what_only_repeats(self) -> None:
        scope = self.own("app/src-tauri/src/plugin_bridge.rs", "app/src/state.ts", "crates/tisty-core/src/lib.rs")
        for flag in ("rust", "rust_fmt", "rust_os", "window", "engines"):
            self.assertTrue(scope[flag], flag)
        for flag in ci_scope.LEFT_TO_MAIN:
            self.assertFalse(scope[flag], flag)

    def test_an_own_pull_request_runs_the_check_whose_own_files_it_changes(self) -> None:
        for flag, path in (
            ("installer", "scripts/installer-smoke.ps1"),
            ("installer", "app/src-tauri/tauri.conf.json"),
            ("installer", "app/src-tauri/nsis/hooks.nsh"),
            ("installer", "app/src-tauri/officials.json"),
            ("desktop", "app/e2e/shard.test.mjs"),
            ("pace", "crates/tisty-gauge/budgets.json"),
            ("pace", "app/scripts/engines/gauged.mjs"),
            ("window_native", "app/scripts/engines.mjs"),
        ):
            self.assertTrue(self.own(path)[flag], path)

    def test_an_own_pull_request_that_changes_ci_runs_everything(self) -> None:
        self.assertEqual(self.own(".github/workflows/ci.yml", "app/src/state.ts"), ci_scope.full_scope())

    def test_an_own_pull_request_to_the_mcp_runs_its_tests_and_no_other_crate(self) -> None:
        for beside in ((), ("README.md",), ("app/scripts/mcp-folders.mjs",)):
            scope = self.own("crates/tisty-cli/src/mcp/tasks/tending.rs", "crates/tisty-cli/tests/mcp_read.rs", *beside)
            self.assertTrue(scope["mcp"], beside)
            self.assertTrue(scope["rust_fmt"], beside)
            for flag in ("rust", "rust_os", "installer"):
                self.assertFalse(scope[flag], (flag, beside))

    def test_the_mcp_beside_what_it_shares_runs_every_crate(self) -> None:
        for beside in (
            "crates/tisty-core/src/mother.rs",
            "crates/tisty-cli/Cargo.toml",
            "locales/en/app/plugins.json",
            "scripts/installer-smoke.ps1",
        ):
            scope = self.own("crates/tisty-cli/src/mcp/tasks/tending.rs", beside)
            self.assertTrue(scope["rust_os"], beside)
            self.assertFalse(scope["mcp"], beside)

    def test_what_the_window_reads_of_the_mcp_runs_the_window_tests_too(self) -> None:
        root = Path(__file__).resolve().parent.parent
        read = {
            found
            for at in (root / "app/src-tauri").rglob("*.rs")
            if "target" not in at.parts
            for found in re.findall(r"crates/tisty-cli/(?:src|tests)/[\w/.-]+", at.read_text(encoding="utf-8"))
        }
        self.assertEqual(read, ci_scope.MCP_READ_BY_THE_WINDOW)
        for path in read:
            self.assertTrue(self.own(path)["rust_os"], path)

    def test_main_runs_the_mcp_with_every_crate(self) -> None:
        scope, _ = ci_scope.classify(["crates/tisty-cli/src/mcp/tasks/tending.rs"], "push")
        self.assertTrue(scope["rust"] and scope["rust_os"] and scope["installer"])
        self.assertFalse(scope["mcp"])

    def test_main_and_a_pull_request_from_outside_run_whole(self) -> None:
        for event in ("push", "pull_request"):
            scope, _ = ci_scope.classify(["app/src/state.ts", "crates/tisty-core/src/lib.rs"], event)
            for flag in ("no_community", "by_flags", "desktop", "installer", "window_native", "pace"):
                self.assertTrue(scope[flag], (event, flag))

    def test_main_sees_what_one_commit_changed_and_a_later_one_put_back(self) -> None:
        # A git hook hands its own GIT_DIR down, and with it this would write in the repository that is being committed.
        alone = {name: value for name, value in os.environ.items() if not name.startswith("GIT_")}
        alone |= {"GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        with tempfile.TemporaryDirectory() as at, mock.patch.dict(os.environ, alone, clear=True):
            def git(*args: str) -> str:
                run = ["git", "-C", at, "-c", "user.name=a", "-c", "user.email=a@b.c", *args]
                return subprocess.run(run, capture_output=True, text=True, check=True).stdout.strip()

            def save(name: str, text: str) -> str:
                Path(at, name).write_text(text, encoding="utf-8")
                git("add", "-A")
                git("commit", "-q", "-m", name)
                return git("rev-parse", "HEAD")

            git("init", "-q")
            green = save("lib.rs", "one")
            save("lib.rs", "two")
            save("notes.md", "x")
            save("lib.rs", "one")
            here = os.getcwd()
            os.chdir(at)
            try:
                self.assertEqual(ci_scope._changed_files("push", "", green), ["lib.rs", "notes.md"])
                self.assertEqual(ci_scope._changed_files("pull_request", green, ""), ["notes.md"])
            finally:
                os.chdir(here)

    def test_every_tracked_file_in_repo_is_classified(self) -> None:
        repo_root = Path(__file__).resolve().parent.parent
        res = subprocess.run(
            ["git", "-C", str(repo_root), "ls-files", "-z"],
            capture_output=True,
            text=True,
            encoding="utf-8",
            check=True,
        )
        tracked = [line for line in res.stdout.split("\0") if line]
        _, unclassified = ci_scope.classify(tracked, "pull_request")
        self.assertEqual(
            unclassified,
            [],
            f"tracked files not classified by ci_scope.py: {unclassified[:10]}",
        )


if __name__ == "__main__":
    unittest.main()
