# LLP 0000: High-Level Design of `read-it`

**Type:** Explainer
**Role:** Root
**Status:** Active
**Systems:** Core
**Author:** Jon Johnson
**Date:** 2026-12-20

`read-it` is a CLI application that allows a user to "narrate" via text-to-speech technology, a PDF document. The intention is to allow users to more easily digest PDFs (via either reading a plain text version, or listening to a narration of the paper)

The goal of the read-it CLI application is a self-contained executable that can be installed in some binary directory, and executed like any other CLI tool available in a user's PATH.

## Motivation

Papers in computer science and math are often published in PDF form (perhaps initially written in LaTeX). I would like to make it easier to learn the content of these papers by allowing myself to a) interact with the written text by copy & pasting data to LLMs and other additional references and b) listening to a recording of the paper when I'm not available to read.

Coupled with advancements in machine learning for text-to-speech and for OCR, we sit at a time where extracting and extending that data for learning is more accessible than ever.

## Architecture

The application consists of a CLI entrypoint, an "OCR model" specializing in taking a PDF document and outputting a markdown file, and a "Audio model" specializing in taking a PDF document OR markdown file (whichever is easiest) and outputting audio, which the CLI saves as an .mp3 file

### CLI Entrypoint

The CLI entrypoint includes a thread that manages the application lifecycle. It's responsible for calling the OCR and audio models, and saving the result to a file.

The CLI application is written in a programming language that allows the resulting binary to be quite slim, and take advantage of compiler advancements in memory safety and correctness

### The Audio & OCR Models

The audio and OCR models are *relatively low-cost* models that enable `read-it` to function. The processes necessary for running the model(s) do not need to be local, they can be served from some inference provider, or infrastructure that's managed in this project.

## Runtime Dependencies

Outside of **what's absolutely necessary**, there should be no dynamic library dependencies. A user should be able to download the application, and it should contain everything necessary to narrate a PDF document. Model inference may be remote, which requires network access and credentials.

## Security

All user input is untrusted. So, we should guard against any potentially malicious input via CLI arguments, or data injected into the subject PDF itself

## LLP

This application uses Linked-Literate Programming.
