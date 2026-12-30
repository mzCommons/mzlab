"""Repeat the first synthetic PASEF ramp's windows on every fragment frame."""
import shutil
import sqlite3
import sys
from pathlib import Path


def make_dia(folder):
    shutil.copytree(Path(__file__).parent / "fixtures/bruker_pasef/x.d", folder)
    db = sqlite3.connect(folder / "analysis.tdf")
    try:
        db.executescript("""
            CREATE TABLE DiaFrameMsMsWindows AS
                SELECT 1 AS WindowGroup, ScanNumBegin, ScanNumEnd,
                       IsolationMz, IsolationWidth, CollisionEnergy
                  FROM PasefFrameMsMsInfo
                 WHERE Frame = (SELECT MIN(Frame) FROM PasefFrameMsMsInfo);
            DROP TABLE PasefFrameMsMsInfo;
            DROP TABLE Precursors;
            UPDATE Frames SET MsMsType=9 WHERE MsMsType=8;
            CREATE TABLE DiaFrameMsMsInfo AS
                SELECT Id AS Frame, 1 AS WindowGroup FROM Frames WHERE MsMsType=9;
        """)
    finally:
        db.close()


if __name__ == "__main__":
    make_dia(Path(sys.argv[1]))
