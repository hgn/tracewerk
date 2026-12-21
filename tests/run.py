"""Run the named holdout tests. Exit 0 only if at least one test ran and all of them passed."""

from pathlib import Path
import sys
import unittest


def main(names):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    result = unittest.TextTestRunner().run(unittest.defaultTestLoader.loadTestsFromNames(names))
    passed = (result.testsRun > 0 and result.wasSuccessful()
              and not result.skipped and not result.expectedFailures)
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
