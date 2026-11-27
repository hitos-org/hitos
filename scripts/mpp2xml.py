# Copyright (c) 2026 Henry Rasenack <info@hitos.org>
# SPDX-License-Identifier: BUSL-1.1
# Part of Hitos. Free to use, also in businesses; selling it or products built on it
# requires a commercial license. Keep this notice. See LICENSE and NOTICE.
"""Converts an .mpp (or another format MPXJ reads) to MSPDI, the MS Project XML.

Usage: python scripts/mpp2xml.py <input.mpp> <output.xml>

Used by `hitos convert plan.mpp`. Needs the `mpxj` package (pip install mpxj) and Java.
Messages follow HITOS_LANG (set by `hitos`), else the system language: English, Spanish or German.
Exit: 0 ok, 2 usage error, 3 MPXJ or Java missing, 4 could not read or write.
"""

import locale
import os
import sys

TEXTS = {
    "usage": ("Usage: mpp2xml.py <input.mpp> <output.xml>",
              "Uso: mpp2xml.py <entrada.mpp> <salida.xml>",
              "Verwendung: mpp2xml.py <eingabe.mpp> <ausgabe.xml>"),
    "install": ("Install MPXJ: pip install mpxj (needs Java)",
                "Instala MPXJ: pip install mpxj (requiere Java)",
                "Installieren Sie MPXJ: pip install mpxj (benötigt Java)"),
    "no_java": ("Java could not be started. Java: {e}",
                "No se pudo iniciar Java. Java: {e}",
                "Java konnte nicht gestartet werden. Java: {e}"),
    "unknown": ("MPXJ does not recognise the format of {src}",
                "MPXJ no reconoce el formato de {src}",
                "MPXJ erkennt das Format von {src} nicht"),
    "failed": ("Could not convert {src}: {e}",
               "No se pudo convertir {src}: {e}",
               "{src} konnte nicht umgewandelt werden: {e}"),
}


def lang() -> int:
    code = os.environ.get("HITOS_LANG") or (locale.getlocale()[0] or "") or os.environ.get("LANG", "")
    code = code.lower()
    return 1 if code.startswith(("es", "spanish")) else 2 if code.startswith(("de", "german")) else 0


def say(key: str, **args) -> None:
    print(TEXTS[key][lang()].format(**args), file=sys.stderr)


def main() -> int:
    if len(sys.argv) != 3:
        say("usage")
        return 2
    src, dst = sys.argv[1], sys.argv[2]
    try:
        import jpype
        import mpxj  # noqa: F401  (registers the MPXJ .jar files on the classpath)
    except ImportError:
        say("install")
        return 3
    try:
        if not jpype.isJVMStarted():
            # Without these options Java fills the console with warnings that do not help the user.
            jpype.startJVM("--enable-native-access=ALL-UNNAMED", "-Dlog4j2.statusLoggerLevel=OFF")
    except Exception as e:  # no Java, or Java not found
        say("install")
        say("no_java", e=e)
        return 3
    try:
        from org.mpxj.reader import UniversalProjectReader
        from org.mpxj.mspdi import MSPDIWriter
    except ImportError:
        # MPXJ versions before 14 use the net.sf.mpxj package.
        from net.sf.mpxj.reader import UniversalProjectReader
        from net.sf.mpxj.mspdi import MSPDIWriter
    try:
        project = UniversalProjectReader().read(src)
        if project is None:
            say("unknown", src=src)
            return 4
        MSPDIWriter().write(project, dst)
    except Exception as e:
        say("failed", src=src, e=e)
        return 4
    return 0


if __name__ == "__main__":
    sys.exit(main())
