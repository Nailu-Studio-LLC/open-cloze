# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

The owner first: an adult learner of academic English who practises at a desk, on a
computer with a physical keyboard, in long sessions. Later, other learners on the hosted
site and people who run their own copy. Phones must work, but they are not the main case.

## Product Purpose

Free, open-source fill-in-the-blank practice for academic English vocabulary, with no
cap on how much you practise. Success: the owner would choose it over a paid app, and can
practise for an hour without meeting a limit.

## Positioning

Unlimited practice that is a paid feature elsewhere. You type the missing word of a real
sentence, hear the sentence, and meet the word again just before you would forget it
(FSRS-7, 90% target retention). The whole app also runs on your own computer.

## Operating Context

- One card after another, by keyboard: read, type, Enter, listen, Enter.
- The first release runs in local mode: one built-in user, no sign-in.

## Capabilities and Constraints

- Available now: summary of due and new words, practice queue, grading, near-miss retry
  (wrong form, typo, or a contextually natural alternative that reveals the first letter
  without a `Hard` penalty), first-and-last-letter hint, "I don't know", failed words
  returning in the session, 10 more new words, and the daily new-word setting (0 to 100).
- No API yet: sign-in, data export, account deletion.
- Nothing may reveal the answer before grading. That includes audio and the width of the
  blank.
- After a wrong answer the user types the correct word once. This is not graded.
- If the network fails, keep the typed answer and offer a retry.
- Practice works without audio.
- All UI text is in `apps/web/src/i18n/en.json`. The UI is in English only for now.
- Not in this version: streaks, leaderboards, multiple choice, translations.

## Brand Commitments

- Name: open-cloze, in lower case.
- Plain, concise English.
- Say "academic English". Never claim a link to TOEFL or ETS.

## Evidence on Hand

- 50 reviewed words with 102 sentences in `content/data/`.
- Generated audio in `content/audio/` on the owner's computer, not in the repo.
- There are no users, testimonials or usage figures. Do not invent any.

## Product Principles

1. Never break the rhythm. No animation, transition or extra click may delay the next card.
2. The keyboard is enough for everything in practice.
3. The sentence comes first. Everything else on the screen serves it.
4. It must be recognisable as open-cloze, not as a template.
5. Credit every sentence's author and licence.

## Accessibility & Inclusion

WCAG 2.2 AA.
