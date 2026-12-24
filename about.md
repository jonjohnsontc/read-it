# Read-It (pls)

This application is designed to take a text written as a PDF, convert it to plain text, and record a narration of the text in such a way that is clear to the user.

The CLI interface allows for someone to a) convert a PDF to text, and b) narrate text in an assortment of voices and styles

## CLI

Usage:

`$ read-it [OPTIONS] <SOME-PDF>` 

Attempts to OCR a PDF to a text format (markdown) and narrate said text in an `mp3` file. 
Both the plain text file and audio file will take the same name of the PDF by default (just with the different extension) and be saved in the current working directory

- If either the default text or audio files exist by name in the current working directory, then the user will be prompted to overwrite one or both

Options:

`--force, -f` 

Bypasses checking for the existence of an audio file and/or markdown file before outputting the new ones

`--output-audio <NAME>` 

Allows the user to customize the name of the output audio file

`--output-text <NAME>`

Allows the user to customize the name of the output markdown file

`--bitrate, -b <IN-BITS-PER-SECOND>`

Allows the user to customize the resolution of the output audio files. 

`--voice <NAME>`

Chooses the voice, using the name the provider gives it

`--style <TEXT>`

Describes how the narration should sound

`--ocr-backend <NAME>` and `--audio-backend <NAME>`

Choose the model backend for this run

`--ocr-option <KEY=VALUE>` and `--audio-option <KEY=VALUE>`

Pass an extra argument to the provider. Both can be repeated

`--strict`

Fails if an option can't be honored exactly, rather than using the closest one

`--quiet, -q`

Sends no output

`--verbose`

Shows details of each request, without credentials or document content

Commands:

- `read-it setup`: choose default backends from a preconfigured set
- `read-it add`: register a model backend
- `read-it list`: show the registered backends
- `read-it remove <NAME>`: remove a backend
- `read-it refresh [PROVIDER]`: fetch a provider's voices, prices and options again
