# Audio Formats

KOTOR handles audio via specialized implementations of the Miles Sound System, utilizing specific prefix wrappers for streaming dialogue, sound effects, and lip-syncing animations.

---


### Implementation Blueprints

| Specification | Core Focus |
|---|---|
| [**WAV (Waveform Audio)**](wav.md) | Modified audio streams typically utilizing a proprietary Miles Sound System prefix wrapper. |
| [**LIP (Lip Synching)**](lip.md) | Timed phonetic animation sequence data mapped explicitly to character speech tracks. |
| [**SSF (Sound Set File)**](ssf.md) | Mapping configuration assigning specific audio events to standard creature interaction triggers (e.g., attacking or dying). |
