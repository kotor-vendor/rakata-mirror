# Testing

How this workspace tests its parsers, and what to check before you trust a result.

## Strategy

We use a gray-box approach: white-box knowledge of the game engine, gathered from the audits under [`formats/`](formats/index.md), is used to build strictly-validated black-box tests. Tests target how the engine actually behaves, not a mock of it.

When you add a new format, include:

*   **Fixture-backed tests.** Full round-trip coverage over synthetic files in `fixtures/`. Never commit real game assets; run `cargo test --test gen_fixtures -- --ignored` to generate them. Byte-exact round-trip assertions are the bar for any format the engine reads byte for byte.
*   **Mutation tests.** A pass confirming the parser rejects malformed and truncated input without panicking, usually through `corruption_matrix.rs`.
*   **Module documentation.** A rustdoc block showing the format layout.

Reference a fixture with `concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/name.ext")` rather than a path relative to the source file, so moving the file does not break it.

## The short version

Every rule below came out of a check in this repository that ran, passed and proved nothing. Each links to the case that produced it, worth reading when one of them bites you.

*   **Make a check prove it arrived.** Count what it examined and assert the count is not zero. A filter matching nothing reports success. See [the test never reaches what it checks](#the-test-never-reaches-what-it-checks).
*   **A generated fixture exercises only what its generator produced.** Child fields it does not build, lists it leaves empty and branches it does not select are all outside the test's reach, and none of them look like gaps from inside it. Same section.
*   **Never build a check's input from the artifact under test.** Whatever is missing from the artifact is then missing from the input that would reveal it, and adding cases cannot break the loop. Same section.
*   **If a check runs over several subjects, breaking one subject must fail it.** An assertion satisfied by any one of them lets its siblings cover for a regression. Same section.
*   **An optional container that defaults to absent hides its children.** Anything reaching them through the parent finds nothing to compare, and nothing to compare reads as agreement. Test the child type directly. Same section.
*   **A fallback with more than one precondition needs a test that removes all of them.** Vary one input and the read takes a branch instead of the fallback. List the reachable states first. Same section.
*   **Recompute derived properties after subsetting.** Membership changed, so anything computed from membership changed with it. See [recompute derived properties after subsetting](#recompute-derived-properties-after-subsetting).
*   **Spot-check a hand-rolled probe against cases you already know, and state its error direction.** A conservative probe and an optimistic one with the same error rate are not equally usable. See [spot-check a hand-rolled probe](#spot-check-a-hand-rolled-probe-against-a-case-you-already-know).
*   **Watch for members that cannot exhibit the property you are counting.** They inflate the count and the arithmetic stays right. See [ask what a count counted](#ask-what-a-count-counted).
*   **A corpus too small to hold a counter-example cannot tell a relationship from a constant.** See [the test repeats the code's mistake](#the-test-repeats-the-codes-mistake).
*   **When a check built from documentation disagrees with the code, the documentation decides** unless you can say from the documentation why it is wrong. Settling it the other way turns the check into a comparison between the code and itself. See [the test acquires a blind spot it did not start with](#the-test-acquires-a-blind-spot-it-did-not-start-with).
*   **A comment explaining why an output can be ignored is a claim,** and it needs the evidence the output would have needed. Running the tests cannot falsify a sentence. See [it found something and a comment explains it away](#it-found-something-and-a-comment-explains-it-away).
*   **Derive a guard from the invariant that survives the change, not from the state that holds now.** A guard asking whether X is still in S, where the change is what removes X from S, reads as solid until the moment it matters. See [it failed and you think the change is fine](#it-failed-and-you-think-the-change-is-fine).
*   **A skip condition on the data is a coverage hole that reports as coverage.** Count what a check compared, not what it visited. See [it passed, and the pass counted the arrival](#it-passed-and-the-pass-counted-the-arrival).
*   **Break it on purpose before you rely on it,** and break each half of a compound check separately. See [break it on purpose](#break-it-on-purpose-before-you-rely-on-it).

## Ask what a count counted

A count can be wrong while its arithmetic is right, because the error is in the population. Three counts in one audit needed a whole category subtracted after the fact.

*   **275 agreeing labels became 114.** A label with copies in several schemas was counted as agreeing when its copies matched. But 117 labels had exactly one copy anybody had examined, and 44 had none. Nothing contradicted them because nothing had an opinion, and "agrees" is not a property a single voice can have.
*   **93 unconditionally-written fields became 83.** Ten had been given a write-site condition earlier in the same session.
*   **58 divergent labels became 42.** A divergence between a path that writes a field and a path that only declares it is not a constraint on sharing anything, because the second path never emits the field for a shared writer to get wrong.

The shared cause: **the inflating members were structurally unable to exhibit the property being counted.** You cannot agree without an opinion, cannot be unconditional if you are conditional, cannot constrain a merge if you never write. In each case the measure looked at the label and the property lived at the label *and its context*.

The third of those was predicted from the first two before it was found. That is what makes it a pattern worth applying rather than three anecdotes, and it is three-for-three rather than a law: check the fourth.

### Recompute derived properties after subsetting

The same error runs the other way. Having crossed those 58 divergences against the write set, the surviving 42 were reported with the axis each divergence had been classified under *before* the crossing. Two of them changed: `OnHeartbeat` and `OnUserDefined` diverged on liveness only because of a mount that declares them and never writes them, so removing non-writers left them diverging on default alone.

Membership changed, so every property derived from membership changed with it. **When you subset a population, recompute its derived properties rather than carrying them across.** One version of this error is a property held by members that cannot exhibit it; this is a property computed on a population that no longer exists.

### Spot-check a hand-rolled probe against a case you already know

Two probes written for these counts had a predicate that did not match the property. One tested "is this path present when the view is default-constructed" as a proxy for "is this field written unconditionally", and returned 31 against a true 83, because a list child is absent at default when the list is empty rather than when the write is conditional. The other missed the multi-line form of a helper whose label is its second string argument, so it under-counted writers.

Both were caught by checking a handful of cases the author already knew the answer to, and neither would have been caught by reading the code again.

Note the direction as well as the size. Under-counting writers removes real constraints, so that probe failed toward "safe to share", the direction that produces a bad merge rather than a noisy report. **A probe's error direction is worth stating alongside its result**, because a conservative probe and an optimistic one with the same error rate are not equally usable.

### A finding is new only relative to what you looked at

Three findings in one session were reported as fresh and turned out to be recorded already: a liveness condition sitting in an issue comment while the issue body listed three, an exclusion whose reasoning was in a comment on the issue it constrained, and a modelling gap already carried by the schema, at the declaration for the path it was about.

The records were good and none of them were reachable from where the question got asked. Before flagging an oddity, check the catalogues that would already hold it: the schema tables, the declaration for the path itself, and the issue comments rather than only the issue bodies.

## What to ask when a check reports something

A test that passes has not necessarily checked anything, and a test that fails has not necessarily found anything. Six failure modes come up often enough here to be worth naming, sorted by what you are looking at when you meet one. **The first three all produce a pass that looks exactly like a real one.**

### The test repeats the code's mistake

If you write a test from the same understanding that produced the implementation, it confirms the two agree. It does not confirm either is right.

The minigame types read their enemy and obstacle lists off the wrong parent. The reader had it wrong, the module diagram in `are.rs` had it wrong, and the round-trip test had it wrong, because one person wrote all three from one reading of the format. Three sources agreeing was a single mistake stored three times, and every enemy and obstacle in the game parsed as absent for as long as the type existed: **95 enemies and 67 obstacles across the four minigame areas**, none of which any test noticed were missing.

Real game files were the only source that could disagree, because they are the only one nobody on this project wrote.

They still have to be numerous enough to tell two explanations apart. A waypoint reader keyed its map note off the note text and derived the `HasMapNote` flag back from it, defended by a comment observing that the two never disagree across the fixture saves.

They do not disagree, and that is not what the fixtures showed. Across a local corpus of save games this repository does not ship, the flag is present on every waypoint while the text is present on a minority. What looked like two fields tracking each other was one field always being written.

**A corpus too small to contain a counter-example cannot distinguish a relationship from a constant**, and the reading that assumes a relationship is the one that then justifies ignoring a field.

### The check is written in the vocabulary of the thing it checks

Two things have to be made comparable before a check can compare them, and when the code under test is what makes them comparable, the check inherits its blind spot exactly.

A typed view models a field if and only if the engine reads it at that path, which is the right rule for reading and the wrong one for writing anything back. A round-trip guard read a file into a view, wrote it out again, and compared the two views. Every field it compared agreed. Every field the view does not model was missing from both sides, because the projection that produced them is the thing that dropped it, so a writer that lost a save's entire session state would have passed. The guard said so in its own documentation: a field the view deliberately ignores never reaches the typed value and therefore cannot make the comparison fail.

Nothing was wrong with the guard. It was correct, it was documented, and it could not have caught this.

**The tell is that the check never leaves the model.** "Read a `Uti`, write a `Uti`, compare the `Uti`s" is a closed loop, and no fact from outside can get in to fail it. That is visible while the test is being written, which is what separates this from a check that turns out afterwards to have been looking at the wrong thing.

**Compare in a vocabulary the code under test did not choose.** Here that is the file's own bytes: read a real file, write the parsed tree back, and compare against what was read. Such a check cannot be fooled by a projection because it never enters one. Two of them exist now, one over a single saved area carrying labels no view models, and one over every GFF the install ships.

### The test never reaches what it checks

The test runs, reports success, and never touches its subject. To catch this, make the test prove it got somewhere rather than prove it found nothing wrong. Count what it examined and assert that count is not zero.

These all shipped:

*   `cargo test <filter>` prints `test result: ok` when the filter matches no tests at all. Use `scripts/test-filter.sh`, which fails when a filter matches nothing.
*   A value comparison walked one side's fields and skipped any label the other side lacked. Renaming a field on both sides passed.
*   Schema checks recurse only where an entry declares child fields, so anything below an entry that declares none was never visited. Three separate checks did this independently. Descending by default, and making "stop at the top level" the thing a caller asks for, is what stops the fourth.
*   A test for diagnostic grouping hit a type-mismatch rule first and returned before it reached the grouping.
*   A check written to catch skipped levels built its input with `Default::default()`, whose lists are empty, so it stopped above every level it existed to cover.
*   A coverage check on `Git` built its input from the schema, which filled `UseTemplates` with an arbitrary non-zero value. That flag selects between two forms of the file, so every run took the same branch and the seven `Saved*` types were never called.

#### A fork taken one way leaves no trace

The last of those deserves care, because unlike the others it leaves no trace: nothing is missing, nothing is empty, and the walk completes normally. It goes one way at a fork, and the other way is invisible.

#### A generated fixture reaches only what its generator built

Three of these share a cause worth stating on its own. **A generated fixture exercises only what its generator produced.** Child fields it does not build, lists it leaves empty, and branches it does not select are all outside the test's reach, and none of them look like gaps from inside the test.

Two more cases go further than that, and each needed its own fix.

**The input is generated from the thing under test.** A check that a view writes no label its schema fails to declare built its input from that same schema. A saved object writes either a `Portrait` resref or a `PortraitId` row index, and `Portrait` was declared nowhere. Because the input came from the schema, no `Portrait` was ever generated, so the read always took the id branch, so the missing declaration was never written, so the check never saw it. This is not a gap in coverage. It is a closed loop: whatever is missing from the artifact is also missing from the input that would reveal it missing, and adding more cases cannot break it. The input has to come from somewhere the artifact does not control.

The first fix for that one kept the loop and still passed. It declared the label on four types and asserted both branches were produced, but the assertion was satisfied by any one type, so reverting a single declaration left three siblings covering for it. When a check runs over several subjects, breaking one subject has to fail it; breaking the set is a weaker test than it looks.

#### The data the check compares is not there

This one is not a skip at all, which is why it is the hardest to see. The walk completes, the schema declares its children, every path is visited, and nothing is passed over illegitimately. A check comparing a type's `Default` against the values the engine's constructor holds reached a nested block through its parent, and the parent's field for that block is an `Option` that defaults to `None`. Nothing is written under it, so every path resolves to nothing, so there is nothing to compare, and having nothing to compare reads exactly like agreement. Six entries sat under it against a `Default` full of zeroes. **An optional container that defaults to absent hides its children from anything reaching them through the parent**, and the remedy is to check the child type directly rather than to make the parent write something it otherwise would not.

It surfaced only because the check had been fixed and the fix was falsified anyway. Making the walk descend was necessary and did not help, and the second failed falsification is what pointed past the walk to the data.

#### The probe changes one thing and the behaviour needs two

 The same reader-defaults check drops one label at a time, which is the right unit for a fallback that fires on its own. A portrait falls back only when `Portrait` and `PortraitId` are both missing, so dropping either one left the other in the file and the read took a branch rather than its fallback. The declaration sat there being compared against nothing. A fallback with more than one precondition needs a test that removes all of them, and the reachable states are worth listing before trusting a probe that varies one input.

### The test acquires a blind spot it did not start with

A test that repeats the code's mistake was wrong from the start. This one was independent and stopped being so, because each disagreement was settled in the code's favour.

A schema entry's absent-value records what the game engine holds for a field a file omits, and it is populated from the audit pages under `docs/src/formats/`. A check compared each reader's fallback against it. That check is worth more than a round-trip precisely because its two sides come from different places and can therefore disagree.

`Utd`'s `Invulnerable` fell back to the file's `Plot` value. The schema entry was changed to match, on the reasoning that the reader looked right. It was not: the engine reads `Invulnerable` before it reads `Plot`, so its fallback sees the constructor's zero and never the file's value, which is what the page says. Every disagreement settled that way turns one more entry into a copy of the reader, and the check quietly becomes a comparison between the code and itself.

When a check built on documentation disagrees with the code, the documentation decides, unless you can say from the documentation why it is wrong.

### It found something and a comment explains it away

The three modes above all describe a check that could not have found the problem. This one found it, said so on every run for months, and was overruled by a comment.

`validate gff` compares the typed views against the vanilla corpus in both directions: labels real files carry that no view models, and labels a view writes that appear in no file. `Repos_Posy` sat in the first list and `Repos_PosY` in the second. That is one field being read under one spelling and written under another, reported twice from two angles. The tool's own module documentation named the pair and explained it as the label-normalization policy working as intended, so the entry read as expected output rather than as a finding. Every container item this library wrote lost its grid position for as long as that note stood.

The note was not lazy. It was written from the same reading of the format that produced the writer, which is a test repeating the code's mistake wearing different clothes. What makes this one worth separating is where it lands: not in a test that agrees with the code, but in prose that removes a disagreeing result from consideration. Running the tests cannot falsify a sentence.

**A comment explaining why an output can be ignored is a claim, and it needs the same evidence as the output it dismisses.** Two habits follow.

Write down what you checked, not just what you concluded. "Known false positive" is unfalsifiable; "these 4215 files carry the label and none carry the other spelling" is something a later reader can re-run and disagree with.

Treat a matched pair as a question. A label the corpus has and the view lacks, alongside a label the view has and the corpus lacks, is not two independent oddities that happen to look alike. It is the shape a rename leaves behind, and it earns a check rather than an explanation.

### It failed and you think the change is fine

Every other mode on this page ends with a real problem going unreported. This one is the opposite: a change worked, and the check said it had failed.

A list of labels the typed views deliberately stop writing needs a guard, because a wrong entry silently drops a field from files that carry it. The obvious guard asks whether each listed label is still in the corpus validator's "written but in no file" set, and it passes today. Then the omission lands, the views stop writing those labels, and a label nobody writes is no longer in that set. Every successfully omitted label reported as a violation.

**A check derived from a set the change mutates cannot stay true after the change it guards.** The tell is a guard asking whether X is still in S, when the change is precisely what removes X from S. It reads as a solid check right up to the moment it matters, because before the change it is correct.

The remedy is to derive the guard from the invariant that should hold afterwards, not from the state that holds now. Here the invariant is "no real file carries this label", which is a fact about the corpus alone and unaffected by what we write, so the guard asks the corpus directly and keeps meaning the same thing on both sides of the change.

This one was caught immediately because it was total: all fifteen labels in the first batch failed at once, which is obviously a broken check rather than fifteen broken fields. **The dangerous version is partial.** Had the list covered a mix of labels, some already omitted and some not, a handful of reds would have looked like findings, and findings get explained.

### It passed, and the pass counted the arrival

Unlike [the test that never reaches what it checks](#the-test-never-reaches-what-it-checks), this one arrives, counts the arrival, and then compares nothing, because the entry it reached opts out.

A schema entry's absent-value records what the engine holds for a missing field, and the reader guard compared each reader's fallback against it. Entries carrying `Unexamined` were skipped, deliberately: nobody has read the page, so there is no constant to compare and failing them would report unread pages as reader defects.

The effect is not "unknown". It is **exempt from every guard**. An unpopulated declaration and a verified-correct one are indistinguishable at the point where it matters, and the entry is still walked, still counted as reached, and still passes the coverage assertion that exists to catch checks which stop short. The arrival counter cannot tell the difference between comparing something and being waved through.

Thirteen saved-form script hooks and two trap fields read empty where the engine holds `"default"` and an armed flag. The guard covering them had a test named after that exact type, a comment about saved-form fallbacks, and green results throughout. Populating the declarations from the audit pages made all nine remaining defects fail on the next run, without touching the guard.

**A skip condition on the data is a coverage hole that reports as coverage.** Count what a check actually compared, not what it visited, and treat any per-entry opt-out as a bucket to be reported rather than a state to be skipped past.

The inversion is worth stating with it. Ranking this work by how often a fallback fires in the corpus put the saved forms last, because their fallbacks never fire: the engine's saver writes saved objects exhaustively, and every one of the fields is present on every saved door entry read. So the population with no corpus evidence is the one where documentation is the only oracle that will ever exist, and a firing-rate ranking sends it to the back of the queue. **A fallback no corpus can reach is not low priority, it is un-falsifiable by measurement**, and it needs the reading rather than less of it.

## Break it on purpose before you rely on it

Reintroduce the defect, run the test, and confirm the assertion you expected is the one that fails. Four of the six modes on this page were caught this way and by nothing else. A test you have never seen fail has not yet earned anything.

When a check depends on two things, break each one separately. A grouping keyed on both a field's path and its reason had to fail differently for each half; that is what made the key defensible rather than merely plausible.

None of this argues for writing more tests. It argues for knowing what the ones you have have actually looked at.
