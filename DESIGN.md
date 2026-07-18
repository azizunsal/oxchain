# OX-CHAIN Design System

OX-CHAIN uses two intentionally different surfaces connected by shared principles.

## Shared principles

- Teach through visible cause and effect.
- Prefer factual neutrality over cryptocurrency promotion.
- Use motion only to explain a state change.
- Pair every color signal with text or line style.
- Keep focus visible and touch targets at least 44×44px.

## Guided lesson

The beginner lesson is a warm editorial laboratory: paper surfaces, ink typography,
generous whitespace, and restrained teal/rust branch colors. Use serif text for teaching
and monospace only for hashes, block IDs, and compact technical labels.

```css
--paper: #f5f0e6;
--paper-raised: #fffdf8;
--ink: #20211f;
--ink-muted: #60635d;
--rule: #b9b2a5;
--branch-a: #216a73;
--branch-b: #b85c38;
--success: #2f6b45;
--error: #a33a32;
--focus: #155eef;
```

Spacing scale: 4, 8, 12, 16, 24, 32, 48, 64px. Corners are 2px. Shadows are avoided.

## Blockchain explorer

The explorer remains a dark, dense technical workspace. It may use monospace type,
compact panels, and status colors because its job is inspection and control rather than
first-time teaching.

Do not mix explorer panels or mining controls into the lesson. Link between the two
surfaces explicitly.
