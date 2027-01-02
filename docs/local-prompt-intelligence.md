# Local prompt intelligence (experimental)

Flux can classify short, English coding prompts using an offline MiniLM embedding model and append an editable, task-specific suggestion. The original wording remains intact. It does not change the selected agent, model, effort, or permission mode. Classification is a nearest-example heuristic, not a trained or calibrated complexity predictor.

## Setup

1. Install a current llama.cpp release, including `llama-server`, for your OS.
2. Download `all-MiniLM-L6-v2-Q8_0.gguf` (25.3 MB) from [Mozilla on Hugging Face](https://huggingface.co/Mozilla/all-MiniLM-L6-v2-GGUF). The file SHA-256 is `ff33740b2eebbd62607d00b92b5b2d72bcff62cdc742bcd506ca0e574bb8e1c3`. Verify the file before use.
3. Choose a private alphanumeric key; use the same key in both processes. Start the server before Flux and leave it running:

```sh
llama-server -m /path/to/all-MiniLM-L6-v2-Q8_0.gguf --alias flux-minilm --embedding --pooling mean --host 127.0.0.1 --port 17987 --api-key YOUR_LOCAL_KEY -ngl 0 -c 2048 -ub 512 -b 512
```

Use only loopback. Do not expose the server publicly. It keeps the model loaded across prompts; the runtime and inference buffers add RAM and disk overhead beyond the model file. Flux does not download or launch the server or ship its native binaries.

4. From the shell launching Flux, set:

```sh
export FLUX_PROMPT_INTELLIGENCE=preview
export FLUX_PROMPT_INTELLIGENCE_KEY=YOUR_LOCAL_KEY
```

PowerShell:

```powershell
$env:FLUX_PROMPT_INTELLIGENCE = "preview"
$env:FLUX_PROMPT_INTELLIGENCE_KEY = "YOUR_LOCAL_KEY"
```

Launch the Flux executable from that same shell. The default with the variable absent is off.

## Use

Enter `/enhance Fix the login error` and press Enter. The command works locally and returns the enhanced text to the composer, where it can be edited or discarded. Press Enter again to send to the selected agent. On uncertainty or local inference failure, the original text is restored without sending it.

Opt in to automatic mode by setting `FLUX_PROMPT_INTELLIGENCE=auto` before launching Flux. Draft analysis starts after a 550 ms pause; pressing Send is never delayed for inference. Only a completed analysis matching the current draft is applied; otherwise the original prompt is sent. Commands, edits, shell mode, replies, subagent messages and drafts with attachments are excluded from automatic mode. Classification is limited to 600 characters and 100 words to avoid long-context truncation. Local analysis receives draft text, not automatically attached file contents. Do not enable auto mode unless you trust your local process. The existing selected coding agent still receives the final prompt as before.

Disable by unsetting the setting or setting it to `off` and restarting Flux.

## Verification

Unit tests cover classification, uncertainty, input bounds, response order and malformed embedding responses. Run `cargo test -p flux-agents prompt_intelligence` and `cargo test -p flux-agents local_embeddings`, then the normal Flux checks and platform builds. Validate actual classification quality and latency against representative prompts and exercise the GUI in preview and automatic modes. The model and server are not committed.
