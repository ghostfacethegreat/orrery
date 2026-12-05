# OpenCode: free-first setup

.Bat uses [OpenCode](https://opencode.ai) as its default terminal coding agent. OpenCode itself is free and open source; model access is provided separately by a model provider. You can use hosted free tiers without downloading a large local model.

You do **not** need Claude Code, a Claude subscription, or OpenCode Go for the workflow below.

## 1. Start OpenCode

From the root of a Git repository:

```sh
opencode
```

Confirm the executable exists with:

```sh
opencode --version
```

If it is missing, install or reconcile .Bat's Standard profile:

```sh
dotbat install --standard
```

The profile detects existing OpenCode installations before attempting to install anything.

## 2. Connect a free model provider

### Option A: Google AI Studio free tier

Google lists a free Gemini API tier with limited model access and free input/output tokens. The exact model availability and quota can change.

1. Create an API key in [Google AI Studio](https://aistudio.google.com/apikey).
2. In OpenCode, run `/connect` and choose **Google**.
3. Enter the API key in OpenCode's provider prompt. Do not paste it into source code, commit it, or put it in a shared config file.
4. Run `/models` and choose a model that Google currently marks as available on its Free tier. The current catalog includes `google/gemini-4-hydrogen` as a free-tier model; verify the current price before selecting it.

**Privacy note:** Google's free-tier terms say submitted content may be used to improve Google products. Do not send credentials, private keys, personal data, or confidential client code through that tier. Use it for public/open-source work or non-sensitive experiments.

### Option B: OpenCode's own free-model offers

OpenCode's catalog currently lists several $0 models, including:

- `opencode/deepseek-v4.1-flash-free`
- `opencode/nemotron-3.5-lightning-free`
- `opencode/mimo-v2.6-flash-free`
- `opencode/flint-40b-free`

Availability is limited-time and can rotate. In OpenCode, use `/connect` to connect the **OpenCode** provider if required, then `/models` to check which free entries are actually available to your account. Do not add credits just to try to make a free model work; choose another free provider if the flow asks for a top-up.

## 3. Keep usage at $0

- Select only models explicitly marked **Free** or priced at **$0**.
- Do not choose paid model variants.
- Do not add prepaid credits or enable auto-recharge.
- Check the provider's current quotas and terms. Free access is not unlimited and may be withdrawn.
- Keep API keys in OpenCode's authentication flow or your local secret manager, never in Git.
- Never send secrets or confidential work to a provider whose data policy you have not reviewed.

## 4. Test the setup

Open a project, start a small task, and confirm that the assistant can read the repository and propose a patch. Review every diff before accepting it. Run the project's own tests after changes.

Useful OpenCode commands:

```text
/connect   # connect or switch providers
/models    # choose a model
/undo      # undo the last assistant change
/redo      # restore an undone change
```

## Official references

- [OpenCode providers](https://opencode.ai/docs/providers)
- [OpenCode Console model list and current free offers](https://opencode.ai/docs/console/models)
- [Google Gemini API pricing and free tier](https://ai.google.dev/gemini-api/docs/pricing)
- [Google AI Studio API keys](https://aistudio.google.com/apikey)
