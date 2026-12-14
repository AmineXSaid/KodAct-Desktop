# Critique: things popping in while KodAct works (`src/ui/pop.rs`)

Seen on Linux under Xvfb (software Vulkan) only, not on Windows. The real app and the real KodAct CLI were driven by a scripted model that reads a file, writes one, runs two test commands (one passes, one fails), then streams a mixed reply. Recorded at 30 fps.

What was seen (pop-dark.png, pop-light.png):

- **Steps spring in:** each new step (Read, Wrote, Run the tests) and result card (the Summary file card) rises 6px and lands about 3% past its place before settling, over 280ms. Steps in a group spring the same way, with the existing stagger.
- **Chips:** as each step finishes, a chip pops in at the working line's right end and fades away after about 2.6s, at most two at once. Seen: "Read notes.md", "+5 summary.md", "12 passed". They are mono caption text in muted ink on the surface, with a hairline border. Failed tests are the only red.
- **Result pills:** a test run's sum replaces its "exit 0" text with a small pill: "12 passed" in the success tint, "1 failed · 11 passed" in the danger tint. It pops in once, when the run finishes in view, and never when an old chat opens.
- **Caret:** while a reply writes, a thin bar breathes after its last word, between 20% and 60% ink over 1s. There is none on a new line, a fence or a table row, or after a heading's marks alone.
- **Working line:** new words rise in over 200ms as the step changes.
- **Reduced motion:** springs and the caret are off (`reveal::animating`, `motion::played`).

Priority issues:

- P2: in light mode the chips sit on white with a hairline border, and they read a little faint at a glance.
- P3: a chip and the working line's meta can crowd on a narrow column. The chips sit over the line's right end, not beside it.
- P3: the caret is U+2502, drawn from a fallback face. Check on Windows that it shows as a thin bar.
