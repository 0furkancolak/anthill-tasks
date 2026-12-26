<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="">

<h1>Anthill Tasks</h1>

Führt die Befehle Ihres Projekts aus, überspringt Aufgaben mit unveränderten Eingaben und startet den Rest parallel.

[Website (Englisch)](https://anthill-tasks.nafru.com/en/) | [Download](https://github.com/0furkancolak/anthill-tasks/releases/latest) | [Sponsern](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Version](https://img.shields.io/github/v/release/0furkancolak/anthill-tasks)](https://github.com/0furkancolak/anthill-tasks/releases/latest)
[![CI](https://github.com/0furkancolak/anthill-tasks/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/anthill-tasks/actions/workflows/ci.yml)
[![Lizenz](https://img.shields.io/badge/Lizenz-Apache--2.0-blue)](LICENSE)

</div>

![Anthill Tasks erklärt, welche Aufgaben warum laufen würden, führt nur die geänderten aus und gibt die Abhängigkeiten als Diagramm aus](docs/ekran.png)

## Warum

Ihr Projekt hat ein paar Schritte: kompilieren, komprimieren, Dokumentation bauen, testen. In einem Skript laufen jedes Mal alle. `make` richtet sich nach dem Datum der Dateien und wiederholt deshalb nach einem Branch-Wechsel in Git Arbeit, obwohl sich eigentlich nichts geändert hat.

Anthill Tasks vergleicht den Inhalt der Dateien. Eine Aufgabe mit gleichen Eingaben, Befehlen und Abhängigkeiten wird übersprungen, und Aufgaben, die nicht aufeinander warten, laufen gleichzeitig.

## Funktionen

- **Nennt den Grund.** `--dry-run` erklärt zu jeder Aufgabe, warum sie laufen oder übersprungen würde, ohne etwas auszuführen.
- **Findet Fehler vorab.** Zyklen, unbekannte Felder und zwei Aufgaben mit derselben Ausgabe werden gemeldet, bevor etwas startet.
- **Wiederholt Unfertiges.** Eine Aufgabe, die fehlschlug, zu lange dauerte oder abgebrochen wurde, gilt nie als aktuell.
- **Lässt keinen Prozess zurück.** Strg+C oder ein geschlossenes Terminal beendet auch die Unterprozesse jeder Aufgabe.
- **Beobachtet Ihre Dateien.** `--watch` startet bei einer geänderten Eingabe nur die betroffenen Aufgaben neu.
- **Holt Ausgaben zurück.** Ein optionaler lokaler Cache stellt die Ausgabe wieder her, wenn Sie zu einer früheren Eingabe zurückkehren.
- **Wächst mit dem Projekt.** Variablen mit `--set`, Aufgabendateien für Unterverzeichnisse, Wiederholungen, Zeitlimits und Aufgaben für ein einzelnes System.
- **Lesbar für Programme.** `--json` gibt jedes Ereignis als JSON-Zeile aus, `--graph` schreibt ein Diagramm für Mermaid oder DOT.

## Installation

**macOS und Linux** mit [Homebrew](https://brew.sh):

```sh
brew install 0furkancolak/tap/anthill-tasks
```

**Windows** mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install anthill-tasks
```

**Installationsprogramme und Archive** finden Sie auf [der Seite der neuesten Version](https://github.com/0furkancolak/anthill-tasks/releases/latest):

| System | Datei |
| --- | --- |
| Windows (x86_64) | `-setup.exe`, installiert nur für Ihr Benutzerkonto und trägt das Programm in `PATH` ein, oder `.zip` |
| Debian und Ubuntu (x86_64) | `.deb` |
| Andere Linux-Systeme (x86_64) | `.tar.gz` |
| macOS (Apple Silicon und Intel) | `.zip` |

Das Mac-Paket ist signiert und von Apple beglaubigt. Die Windows-Dateien sind nicht signiert, deshalb warnt Windows, wenn Sie eine von Hand heruntergeladene Datei öffnen. Ob ein Download unbeschädigt ist, können Sie mit der Datei `SHA256SUMS` auf derselben Seite prüfen.

**Aus dem Quellcode** mit Rust 1.89 oder neuer:

```sh
git clone https://github.com/0furkancolak/anthill-tasks
cd anthill-tasks
cargo install --locked --path .
```

## Schnellstart

Aufgaben stehen in einer Datei namens `tasks.toml`. `anthill-tasks --init` schreibt ein lauffähiges Beispiel. Unter macOS und Linux ist es dieses:

```toml
[vars]
name = "world"

[tasks.greeting]
description = "Writes a greeting"
outputs = ["build/greeting.txt"]
vars = ["name"]
commands = ['mkdir -p build', 'echo "Hello, $name" > build/greeting.txt']

[tasks.show]
description = "Shows the greeting, every time"
inputs = ["build/greeting.txt"]
deps = ["greeting"]
always = true
commands = ["cat build/greeting.txt"]
```

```sh
anthill-tasks --init                   # eine Beispieldatei tasks.toml schreiben
anthill-tasks                          # alles ausführen, was nicht aktuell ist
anthill-tasks show --set name=Ada      # dieselbe Aufgabe mit einem anderen Wert
anthill-tasks --dry-run                # zeigen, was warum laufen würde
anthill-tasks --watch                  # bei jeder Änderung neu ausführen, Strg+C beendet
```

Die Befehle laufen in `sh`, unter Windows in `cmd` mit anderer Syntax. Die Aufzeichnungen liegen in `.anthill-tasks` neben der Aufgabendatei, und Git ignoriert dieses Verzeichnis ohne weitere Einstellung. Ihre eigenen Ausgaben wie `build/` gehören in Ihre `.gitignore`.

## Grenzen

- **Beachtet wird nur, was in der Aufgabe steht.** Eine andere Datei, eine nicht genannte Umgebungsvariable oder eine neue Compiler-Version löst keinen neuen Lauf aus.
- Eine Aufgabe, die die Ausgabe einer anderen liest, muss diese in `deps` nennen. Vor einem fehlenden Eintrag wird nur gewarnt, wenn er sich aus `inputs` und `outputs` ergibt.
- Hintergrundprozesse enden mit ihrer Aufgabe. Einen dauerhaften Server kann eine Aufgabe also nicht starten.
- In einem Verzeichnis ist nur ein Lauf gleichzeitig möglich, und `--watch` zählt als Lauf.
- Der Ausgabe-Cache ist lokal. Einen entfernten Cache gibt es nicht.
- Ein kurzer, vorhersehbarer Wert aus `env` lässt sich anhand seines Hashs in den Aufzeichnungen erraten. Unter Windows können andere Benutzerkonten die Aufzeichnungen unter Umständen lesen, wenn das Projekt außerhalb Ihres Benutzerordners liegt.
- Pfade werden so verglichen, wie sie geschrieben sind. `build/a` und `Build/A` sind auf den meisten Mac- und Windows-Laufwerken dieselbe Datei, was aber nicht bemerkt wird.
- **Unter Windows hat es noch niemand von Hand benutzt.** Die Tests laufen dort auf einem Rechner von GitHub mit Windows Server 2022. Der Intel-Teil des Mac-Pakets lief mit Rosetta, nicht auf einem echten Intel-Mac.

Was auf welchem System nicht ausprobiert wurde, steht in der [vollständigen Liste](docs/usage.md#limits).

## Dokumentation

- [Referenz auf Englisch](docs/usage.md): alle Optionen und Felder einer Aufgabe, Variablen, eingebundene Dateien, der Ausgabe-Cache, Windows, JSON-Ereignisse, die Funktionsweise und sämtliche Grenzen. Eine deutsche Fassung gibt es nicht.
- [Änderungen](CHANGELOG.md) (Englisch)
- [Sicherheit](SECURITY.md) (Englisch)

## Mitmachen

Fehler und Ideen können Sie als [Issue](https://github.com/0furkancolak/anthill-tasks/issues) melden. Bevor Sie eine Änderung einreichen, sollten `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` und `cargo test --locked` fehlerfrei durchlaufen. Sicherheitslücken gehören nicht in ein öffentliches Issue. Wie Sie sie vertraulich melden, steht in [SECURITY.md](SECURITY.md).

## Unterstützen

Anthill Tasks ist kostenlos. Wenn Ihnen das Programm hilft, können Sie die Arbeit über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen. Alle Funktionen bleiben in jedem Fall kostenlos.

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der enthaltenen Bibliotheken stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Entwickelt von [Nafru](https://nafru.com). Für alles andere gibt es die [Kontaktseite](https://nafru.com/de/kontakt).
