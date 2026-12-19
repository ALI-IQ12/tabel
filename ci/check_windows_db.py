"""Check the real Windows profile created on first launch of the installer."""
from pathlib import Path
import sqlite3
import sys


def verify(path):
    with sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True) as db:
        if db.execute("PRAGMA quick_check").fetchall() != [("ok",)]:
            raise ValueError("Invalid SQLite database")
        tables = {row[0] for row in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}
        required = {"school_settings", "teachers", "sections", "timetable_entries"}
        if not required.issubset(tables):
            raise ValueError(f"Missing tables {required - tables}")
        print("Verified SQLite schema and integrity", len(tables), "tables")


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
