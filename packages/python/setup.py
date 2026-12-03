from pathlib import Path

from setuptools import setup
from setuptools.command.bdist_wheel import bdist_wheel


class WindowsWheel(bdist_wheel):
    def finalize_options(self):
        super().finalize_options()
        self.root_is_pure = False

    def get_tag(self):
        return "py3", "none", "win_amd64"

    def run(self):
        runtime = Path(__file__).parent / "src/mimetism/_bin/mimetism.exe"
        if not runtime.is_file():
            raise RuntimeError(
                "Build the SDK packages with scripts/build_packages.py from the workspace."
            )
        super().run()


setup(cmdclass={"bdist_wheel": WindowsWheel})
