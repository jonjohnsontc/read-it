# Read-It (pls)

This application is designed to take a text written as a PDF, convert it to plain text, and record a narration of the text in such a way that is clear to the user.

The CLI interface allows for someone to a) convert a PDF to text, and b) narrate text in an assortment of voices and styles

## CLI

Usage:

`$ read-it [OPTIONS] <SOME-PDF-OR-MARKDOWN>` 

Attempts to OCR a PDF to a text format (markdown) and narrate said text in an `mp3` file. 
Both the plain text file and audio file will take the same name of the PDF by default (just with the different extension) and be saved in the current working directory

Given a markdown file (`.md` or `.markdown`) instead of a PDF, it skips the OCR step and only narrates. Use this after correcting the text, or to retry a failed narration without paying for OCR again

- If either the default text or audio files exist by name in the current working directory, then the user will be prompted to overwrite them. Any answer but yes stops the run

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

Fails if an option can't be honored exactly, rather than using the closest one. Also fails if the provider's current prices and options can't be fetched, rather than using the saved copy

`--max-cost <USD>`

The most a run may cost, by estimate. The default is 5. The final bill can be somewhat higher

`--max-pdf-size <MB>`, `--max-text-size <MB>` and `--max-audio-size <MB>`

The largest PDF, converted text and audio to accept. These can't exceed the provider's own limits

Each limit can also be set with an environment variable: `READ_IT_MAX_COST`, `READ_IT_MAX_PDF_SIZE`, `READ_IT_MAX_TEXT_SIZE` and `READ_IT_MAX_AUDIO_SIZE`. A flag beats a variable

`--no-strict`

Turns off `strict` from the configuration file for one run

`--quiet, -q`

Sends no output, except errors. Fails if the provider's current prices and options can't be fetched

`--verbose`

Shows details of each request, without credentials or document content

Commands:

- `read-it setup`: choose default backends from a preconfigured set
- `read-it add <NAME> --kind <ocr|audio> --provider <NAME> --model <NAME>`: register a model backend
- `read-it list`: show the registered backends
- `read-it remove <NAME>`: remove a backend
- `read-it refresh [PROVIDER]`: fetch a provider's voices, prices and options again
