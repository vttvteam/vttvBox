import unittest
from contextlib import redirect_stdout
from datetime import date
from io import StringIO

from check_supply_chain import check_exception


class ZbusTest(unittest.TestCase):
    def test_last_day_warns(self):
        with redirect_stdout(StringIO()) as output:
            check_exception(date(2027, 1, 25), {"5.19.0", "6.9.0"})
        self.assertIn("::warning::RUSTSEC-2026-0724", output.getvalue())
        self.assertIn("2027-01-26", output.getvalue())

    def test_expired_or_unreviewed(self):
        with self.assertRaises(SystemExit):
            check_exception(date(2027, 1, 26), {"5.19.0", "6.9.0"})
        with self.assertRaises(SystemExit):
            check_exception(date(2026, 12, 27), {"5.19.0", "6.7.0"})
