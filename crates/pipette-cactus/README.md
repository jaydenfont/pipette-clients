# pipette-cactus


**Name**: Jayden Font\
**Role**: Member of Technical Staff, Inference Systems\
**Take Home Assignment**: Cactus Benchmarking
## Goal
The goal of this take home assignment was to fork Pipette and measure end-to-end latency for a chosen model on the Cactus inference engine (https://github.com/cactus-compute/engine). The benchmark needed to run on an Android device through a Rust command-line tool.
## Summary

I ran end-to-end latency benchmarking for LFM2.5-350M (4-bit) using the Cactus inference engine, on an AYN Thor. E2E latency was **278.9 ms at 8+8** (in/out tokens) and **6085.2 ms at 512+256**. I got the initial setup working with LFM2-VL-450M (text only), since Cactus has a working conversion that was quick to download (this whole process took ~1.5-2 hours). After that, I ran LFM2.5-350M and then LFM2-2.6B since I was curious about trying a larger model ([details](#results)). 

After some performance analysis (see [Performance Analysis](#performance-analysis)), I also conducted 127+8 and 128+8 runs for LFM2.5-350M.

These tests didn't run in a temperature-controlled environment and there were some nuances with Cactus mentioned below that led to varying results. For comparison, I also ran benchmarks for the same models on my Thor through llama.cpp using Pipette. In general, llama.cpp performed better than Cactus in my tests which seemed to be due to a combination of threading behavior, prompt token processing, and potentially other differences.

The implementation includes a new Rust crate `pipette-cactus` that I used for testing.

## Results
Measured on an AYN Thor with these [settings](#settings).

These results show end-to-end latency (`total_time_ms`), averaged over 5 repetitions. CV is the standard deviation as a percentage of the mean. If a run diverged too much from the mean (CV > 10%) I considered it "unstable"

| Model | Cell (in+out) | Cactus mean (ms) | Coefficient of variation (CV) | llama.cpp mean (ms) | Coefficient of variation (CV) | Cactus ÷ llama.cpp | Notes |
|---|---|---|---|---|---|---|---|
| LFM2.5-350M | 8+8 | 278.9 | 0.4% | 115.8 | 10.6% | **unstable** | llama.cpp side above 10% CV |
| LFM2.5-350M | 256+256 | 4663.0 / 7326.2 | 8.7% / 20.3% | 2508.2 | 5.6% | **unstable** | 2 attempts disagree ([why](#variance-between-attempts)) |
| LFM2.5-350M | 512+256 | 6085.2 | 0.5% | 2918.2 | 1.2% | 2.1× | |
| LFM2-VL-450M | 8+8 | 276.5 | 1.7% | 126.3 | 7.4% | 2.2× | text only |
| LFM2-VL-450M | 256+256 | 4837.1 | 0.9% | 2428.5 | 0.6% | 2.0× | text only |
| LFM2-2.6B | 8+8 | 1102.4 / 1343.4 | 23.1% / 15.4% | 431.6 | 2.3% | **unstable** | 2 attempts, both above 10% CV |
| LFM2-2.6B | 256+256 | 18227.5 | 0.6% | 13225.5 | 2.0% | 1.4× | |

- **Attempts:** Cactus cells ran once unless two values are shown. llama.cpp ran once per cell.
- **Cactus:** commit `11df05f1`, CQ4 bundles, with the default setting of 5 threads. This runs **in-process**.
- **llama.cpp:** `b11399`, CPU only, `Q4_0` GGUF models from Liquid, 8 threads (the same number as what my AYN Thor supports), which I ran through `pipette benchmarks run` (`llama-server` over HTTP) on the same console with the same settings and prompt tokens.
- This is not a pure engine comparison since the 4-bit formats and decoding differ (see [Methodology](#methodology)).

llama.cpp was also faster at the same thread count as Cactus (5), and was even faster than at 8 threads. This *may* be because 3 of the 8 cores on the Thor are efficiency cores, so if work is delegated there then other cores may be held up waiting for work on those to finish. As an example, here are two cells:

| LFM2.5-350M, mean (ms) | Cactus (5 threads) | llama.cpp (8 threads) | llama.cpp (5 threads) |
|---|---|---|---|
| 256+256 | 4663.0 / 7326.2 (unstable) | 2508.2 | 1940.0 |
| 512+256 | 6085.2 | 2918.2 | 2271.5 |

The tool prints its result as JSON, for example the [LFM2-VL-450M 256+256 run](model_io/result_lfm2-vl-450m-cq4_256_256.json). That file is the output of a later rerun, so its time differs a little from the table's.

### Performance Analysis

To see why Cactus was slower, I compared its own prompt reading and generation speeds (from a temporary logging build) with `llama-bench` on the same console.
- **Threading:** This seemed to be a major contributor. Going from 1 to 5 threads, llama.cpp read LFM2.5-350M prompts 2.4x faster, but Cactus only 1.2x, and Cactus did not generate any faster. On 256+256, 1 thread was steady, while 3 and 4 threads were erratic (three repetitions each).
- **Single thread:** When forced to run in one thread, llama.cpp is still faster (1.4x to 1.6x at prompt reading, and 4% to 16% at generation).
- **Short prompts:** Cactus reads prompts in chunks of 128 tokens, so a prompt with fewer than that is processed one token at a time. On LFM2.5-350M, the first token took 2.0 s with a 127-token prompt and 0.52 s with 128 tokens. I ran two extra end-to-end cells either side of the cutoff to measure it:

| LFM2.5-350M | Cactus mean (ms) | Coefficient of variation (CV) | llama.cpp mean (ms) | Coefficient of variation (CV) | Cactus ÷ llama.cpp |
|---|---|---|---|---|---|
| 127+8 | 2372.3 | 4.3% | 282.0 | 3.1% | 8.4× |
| 128+8 | 714.7 | 4.8% | 274.2 | 2.6% | 2.6× |

#### Variance between attempts

Some of the inconsistency seemed to be due to core placement / thread pinning. Android sometimes pauses a fast core, so Cactus can't pin a thread to it, and when that thread lands on a slow core LFM2.5-350M takes about 4.5 s instead of 3.9 s at 256+256. That doesn't explain the 7.3 s second attempt, since even after forcing those threads onto slow cores it gave at most 4.9 s. I couldn't reproduce that result, so I don't have a concrete explanation for why that particular attempt was so high.

## What was left out
- **Coverage:** I only ran end-to-end latency, batch size 1, at 8+8 and 256+256 (plus 512+256, 127+8 and 128+8 for LFM2.5-350M)
- **Memory usage and thread control:** I did not measure memory. I only varied `CACTUS_NUM_THREADS` to diagnose speed; the reported results use Cactus's default.
- **GPU and NPU:** CPU only. I looked into running on the NPU as well, but Cactus does not support Hexagon and the Thor's unrooted firmware stops processes from loading the DSP libraries.
- **A controlled thermal environment:** see [Settings](#settings).

Integration, process isolation, installation and model download are covered below.

## What would remain for a full Pipette runtime
1. **Licensing.** Cactus is free only for some users (see [Cactus's licence](https://github.com/cactus-compute/engine/blob/main/LICENSE)). I included it as a git submodule for this exercise, but a full integration by Liquid may require a commercial license.
2. **Pipette-Mgmt Support:** The server layer would need to be aware of Cactus. This would include a Runtime to identify Cactus and Planner support so the server could properly validate and launch benchmarks.
3. **Client integration:** The crate still needs to be wired into `pipette-cli`, so it can be run with `pipette benchmarks run` and submit its results.
4. **Comparability:** Cactus's benchmark call has a few quirks. It applies a 1.1 repetition penalty, doesn't mask the end-of-sequence token, and echoes back the requested token counts.
I looked into addressing those but they are not exposed via the public API. For this exercise, I opted not to modify Cactus or wrap any of its internals.
5. **Run it as a separate process:** Right now the Cactus engine is running in the same process as the CLI. We'd likely want it to run as a separate process to match some of the other engines.
6. **Distribution:** I included Cactus as a Git submodule that you build by hand. Pipette would need to install versioned Cactus builds instead.
7. **Model fetching:** For this exercise, I used Cactus' own tool for downloading or converting compatible models and pushed the model to my device via ADB. In a full implementation, Pipette would handle fetching and loading the model onto the device.
8. **Wider coverage:** Other benchmarks and prompt variations.
9. **CI** that builds the Android binary. Today CI would only compile and test the host side.

## Links
- Pipette Client fork (branch `cactus-e2e`): https://github.com/jaydenfont/pipette-clients/tree/cactus-e2e
- LFM2-VL-450M: https://huggingface.co/Cactus-Compute/LFM2-VL-450M (LFM model already converted to run in Cactus)
- LFM2.5-350M: https://huggingface.co/LiquidAI/LFM2.5-350M (I converted this one to run in Cactus)
- LFM2-2.6B: https://huggingface.co/LiquidAI/LFM2-2.6B (I converted this one to run in Cactus)

## Environment
AYN Thor Pro (Snapdragon 8 Gen 2, 12 GB RAM, Android 13, stock unrooted firmware), CPU only. I ran the tests over ADB from an M5 MacBook Air. Claude Code was used to assist in research and implementation.

## How to Build
In order to build this fork, you need to first compile the Cactus engine for Android. Similar to llama.cpp, I've added Cactus as a git submodule under `vendor/cactus`, which I pinned to commit `11df05f1` (3 commits after `v2.2.2`).

Prerequisites:
- **CMake** (for Cactus's Android build): `brew install cmake` (for MacOS)
- **Rust**, installed with [rustup](https://rustup.rs)
- **Python 3.12** (for Cactus's model download tool): `brew install python@3.12` (for MacOS)
- **Android SDK and NDK**: install [Android Studio](https://developer.android.com/studio), open
  Settings > Languages & Frameworks > Android SDK > SDK Tools, and select
  **NDK (Side by side)** and **Android SDK Platform-Tools** (provides `adb`).
  Tested with NDK 30.0.16248370.

1. Clone this fork and fetch Cactus:

   ```bash
   git clone --branch cactus-e2e https://github.com/jaydenfont/pipette-clients
   cd pipette-clients
   git submodule update --init --depth 1 vendor/cactus
   ```

2. Point to the NDK and `adb`:

   ```bash
   export ANDROID_NDK_HOME="$HOME/Library/Android/sdk/ndk/30.0.16248370"
   export PATH="$HOME/Library/Android/sdk/platform-tools:$PATH"
   ```

3. Compile Cactus for Android. This builds it as both a static and a shared library; the static one is linked into the tool.

   ```bash
   vendor/cactus/android/build.sh
   ```

4. Build the tool:

   ```bash
   TC=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64   # linux-x86_64 on Linux
   export CC_aarch64_linux_android=$TC/bin/aarch64-linux-android24-clang
   export AR_aarch64_linux_android=$TC/bin/llvm-ar
   export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$TC/bin/aarch64-linux-android24-clang
   rustup target add aarch64-linux-android
   cargo build -p pipette-cactus --release --target aarch64-linux-android
   ```

Cactus is linked only for Android, so host builds and tests (`cargo test -p pipette-cactus`) need neither Cactus nor the NDK. To link a different Cactus checkout, set `CACTUS_ENGINE_DIR` to it.

## How to Run

First you'll need to get the models. There's already a 4-bit conversion of LFM2-VL-450M for Cactus that I decided to use. For the other models (LFM2.5-350M and LFM2-2.6B), I downloaded and converted them myself since the models from Cactus' [Huggingface repository](https://huggingface.co/Cactus-Compute/models?search=lfm) were not compatible with this version of the engine. 

The steps below download LFM2-VL-450M and write it to `vendor/cactus/weights/lfm2-vl-450m-cq4`.

```bash
(cd vendor/cactus && source ./setup && cactus download LiquidAI/LFM2-VL-450M)
adb shell mkdir -p /data/local/tmp/cactus_models
```
And this is how I converted the other LFM models (use `LiquidAI/LFM2-2.6B` for the larger one):
```bash
(cd vendor/cactus && source ./setup && cactus build --python &&
  cactus convert LiquidAI/LFM2.5-350M weights/lfm2.5-350m-cq4 \
    --cache-context-length 1024 \
    --components decoder_step,lm_encoder_step,lm_encoder_text_chunk,decoder_prefill_chunk,decoder_embed_chunk)
```

You can then push it to the device with:

```bash
adb push target/aarch64-linux-android/release/pipette-cactus /data/local/tmp/
adb push vendor/cactus/weights/lfm2-vl-450m-cq4 /data/local/tmp/cactus_models/
adb shell /data/local/tmp/pipette-cactus \
  --model /data/local/tmp/cactus_models/lfm2-vl-450m-cq4 \
  --prefill-tokens 256 --decode-tokens 256 --hottest-below-c 38
```

## Implementation
The main entry point is the `run` function exported by `crates/pipette-cactus/src/lib.rs`. Like other engine backends, it receives a model and benchmark definition, validates them and executes the benchmark on the device. It is not yet wired into `pipette benchmarks run`.

The command-line tool turns off Cactus's telemetry and cloud handoff (`CACTUS_NO_CLOUD_TELE=1`, `CACTUS_DISABLE_CLOUD_HANDOFF=1`), and `run` refuses to start unless both are set.

## Benchmarking On-Device

### Settings
- Temperature limit raised from Pipette's 34°C to 38°C (`--hottest-below-c 38`), because the Thor idles around 34-38°C. **Results are not comparable with runs gated at 34°C.**
- The gate's held-touch check is off on this device
- Fan mode "Sport" (`fan_mode=5`)
- Normal performance mode (`performance_mode=0`), to limit heat
- Screen off, AC power
- Batch size 1, five repetitions

### Methodology

I wanted the numbers to follow Pipette's existing end-to-end latency methodology, so I reused its prompt builder, repetition loop, statistics and readiness gate rather than writing my own. For each benchmark:
- I ran one warm-up, then five repetitions, with the readiness gate before each repetition
- The reported numbers are the mean and sample standard deviation
- The prompt is exactly the requested number of tokens, including the model's start-of-text token
- The timer covers tokenizing the prompt and generating the output
  - For the 8+8 run, tokenization took around 3ms. For 256+256, it took 110ms. 
  - Cactus also has a 20 ms pause where it checks how busy each core is before pinning the calling thread to one. I debated counting this in the timing or not, but I ultimately decided to count it since this is a normal part of Cactus' inference when not running in a benchmark.
- Each repetition starts from an empty KV cache and generates exactly the requested number of tokens

There are a few places where Cactus behaves differently:
- It always applies a 1.1 repetition penalty (otherwise decoding is greedy)
- It doesn't mask the end-of-sequence token like Pipette's llama.cpp path does. The model can choose it, and Cactus keeps generating until it reaches the requested count anyway.

### Model input and output

Out of curiosity, I wanted to see what the input prompt and generated tokens were for the benchmarks. The input is the first part of Pipette's seed text, cut to the exact token count (including LFM2's start-of-text token). All three models got the same input. Each file below has the input and output text and token IDs:

| Model | 8+8 | 256+256 |
|---|---|---|
| LFM2.5-350M | [JSON](model_io/lfm2.5-350m-cq4_8_8.json) | [JSON](model_io/lfm2.5-350m-cq4_256_256.json) |
| LFM2-VL-450M | [JSON](model_io/lfm2-vl-450m-cq4_8_8.json) | [JSON](model_io/lfm2-vl-450m-cq4_256_256.json) |
| LFM2-2.6B | [JSON](model_io/lfm2-2.6b-cq4_8_8.json) | [JSON](model_io/lfm2-2.6b-cq4_256_256.json) |

I captured these with a temporary logging build and saved them in `pipette-clients/crates/pipette-cactus/model_io` (they're only committed for the purpose of this exercise).

LFM2.5-350M and LFM2-2.6B chose end-of-sequence partway through their 256 tokens, so the text after that point is unrelated and can turn repetitive. This is the masking difference described above.

## What was run, and AI use

- **Run:** Benchmarking LFM2.5-350M, LFM2-VL-450M and LFM2-2.6B (all 4-bit) at 8+8 and 256+256 (plus 512+256, 127+8 and 128+8 for LFM2.5-350M), llama.cpp at the same sizes for comparison, and the crate's 28 host tests.
- **Not run:** an emulator or any other device, submission to `pipette-mgmt`, and Pipette's CI.
- **AI use:** I used Claude Code to assist with research and implementation. 