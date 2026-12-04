import unittest

from builtin_imports import unsafe_imports


class BuiltinImports(unittest.TestCase):
    def test_grouped_import_and_reexport(self):
        source = 'pub use crate::{shared::Label, mail::{self as inbox, Entry}};'
        self.assertEqual(unsafe_imports(source, ('rss',), {'rss', 'mail'}), [(1, 'mail')])

    def test_relative_and_aliased_paths(self):
        source = 'use crate as root;\nfn run() { root::mail::refresh(); super::super::mail::refresh(); }'
        self.assertEqual(unsafe_imports(source, ('rss', 'reader'), {'rss', 'mail'}), [(2, 'mail')])

    def test_same_extension_and_comments_are_allowed(self):
        source = 'use crate::rss::reader;\n// use crate::mail;\nlet text = "crate::mail::secret";'
        self.assertEqual(unsafe_imports(source, ('rss',), {'rss', 'mail'}), [])


if __name__ == '__main__':
    unittest.main()
