import unittest
from pathlib import Path

from sync_docs_site import rewrite_source_links


class UnicodeDocsLinksTests(unittest.TestCase):
    def test_source_examples_become_repository_links_with_fragments(self):
        source = "[Example](../../examples/unicode-text-composition/main.skd#L1)"
        source_path = Path(__file__).resolve().parent.parent / "docs/internal/TEXT_UNICODE_JOIN_SYMBOLS_RU.md"
        self.assertEqual(
            rewrite_source_links(source, "internal/text-unicode-join-symbols", source_path=source_path),
            "[Example](https://github.com/eoshipnyagov/Skadi-Language/blob/master/examples/unicode-text-composition/main.skd#L1)",
        )

    def test_missing_sources_and_paths_outside_repository_are_not_hidden(self):
        source_path = Path(__file__).resolve().parent.parent / "docs/internal/TEXT_UNICODE_JOIN_SYMBOLS_RU.md"
        for source in ("[Missing](../../examples/does-not-exist.skd)", "[Outside](../../../outside.skd)"):
            self.assertEqual(rewrite_source_links(source, "internal/text-unicode-join-symbols", source_path=source_path), source)

    def test_relative_internal_source_link_becomes_a_site_route(self):
        source = "[API](internal/TEXT_UNICODE_SCALAR_API_RU.md#ownership)"
        self.assertEqual(
            rewrite_source_links(source, "user/unicode-rollout"),
            "[API](../internal/text-unicode-scalar-api.md#ownership)",
        )

    def test_migration_checkpoint_links_have_registered_routes(self):
        for name, route in (
            ("LANGUAGE_BACKLOG_RU.md", "language-backlog"),
            ("TEXT_UNICODE_LIST_COST_RU.md", "text-unicode-list-cost"),
            ("TEXT_UNICODE_SOURCE_IO_RU.md", "text-unicode-source-io"),
            ("TEXT_UNICODE_FILESYSTEM_RU.md", "text-unicode-filesystem"),
            ("TEXT_UNICODE_FILE_RESOURCES_RU.md", "text-unicode-file-resources"),
            ("TEXT_UNICODE_RECORD_METHODS_RU.md", "text-unicode-record-methods"),
        ):
            with self.subTest(source=name):
                self.assertEqual(rewrite_source_links(f"[Checkpoint]({name})", "internal/text-unicode-migration"), f"[Checkpoint]({route}.md)")

    def test_english_links_use_the_english_page_suffix(self):
        source = "[Status](../docs/SKADI_UNICODE_ROLLOUT_RU.md)"
        self.assertEqual(
            rewrite_source_links(source, "user/language-quick-reference", english=True),
            "[Status](unicode-rollout.en.md)",
        )

    def test_code_and_external_links_are_not_rewritten(self):
        source = "```skadi\n[Status](SKADI_UNICODE_ROLLOUT_RU.md)\n```\n[Web](https://example.com/a.md)"
        self.assertEqual(rewrite_source_links(source, "user/unicode-rollout"), source)


if __name__ == "__main__":
    unittest.main()
