import unittest

from sync_docs_site import rewrite_source_links


class UnicodeDocsLinksTests(unittest.TestCase):
    def test_relative_internal_source_link_becomes_a_site_route(self):
        source = "[API](internal/TEXT_UNICODE_SCALAR_API_RU.md#ownership)"
        self.assertEqual(
            rewrite_source_links(source, "user/unicode-rollout"),
            "[API](../internal/text-unicode-scalar-api.md#ownership)",
        )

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
