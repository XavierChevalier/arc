# Performance

    cargo xtask bench --against /usr/bin/chromium

builds the browser as users get it, then measures it beside another one that takes the options of
Chromium. Without `--against` it is measured alone. It takes about five minutes, during which the
machine should do nothing else. Nothing passes or fails: figures depend on the machine, and only
those of the same run can be compared.

Where Chromium's sandbox cannot work, in a container for instance, `--no-sandbox` is given to both.

## Beside another browser

Measured on 22 December 2026, on a virtual machine with 4 processors, 15 GB of memory and **no
graphics card**, with Chromium 158 inside Solstice.

|  | Solstice | Google Chrome for Testing 159 |
| --- | ---: | ---: |
| From the launch to a page on screen | 367 ms (350 to 404) | 237 ms (215 to 249) |
| Pictures of a page that scrolls | 60.0 per second | 60.0 per second |
| Of which came late | 0.0 % | 0.0 % |
| Memory with one page | 547 MB | 475 MB |
| Memory with ten pages | 717 MB | 603 MB |
| Processor while ten pages rest | 0.4 % | 0.2 % |

Pages scroll as regularly. The launch takes 130 ms more, and ten pages 114 MB more, of which 72 are
there with a single page: they are the price of an interface and a renderer of our own beside those
of Chromium.

How each figure is obtained:

- **Launch**: from the start of the program, with an empty profile, to the moment the page says that
  something of it was painted. The middle of seven, after one that does not count; the least and the
  most are between parentheses. Browsers take turns.
- **Scrolling**: a page of 1,200 cards with shadows and gradients scrolls by itself for four
  seconds. A picture is late when it comes more than 25 ms after the previous one. This is what the
  page sees: the time our renderer takes to compose it is not in it.
- **Memory**: that of every process of the browser, eight seconds after the pages have settled. On
  Linux, what processes share is divided between them (PSS). macOS does not say it: what is shared
  is counted several times there, and figures of the two systems cannot be compared.
- **Rest**: the time spent on a processor over eight seconds without touching anything.

The ten pages are tabs of one window, and each says whether it is on screen. If a browser shows more
than one the comparison is refused, since a page on screen costs more than a tab behind it.

## The interface

    cargo run -p solstice --example fluidity --release -- 1000

is also played by the benchmark, with 10, 100 and 1,000 tabs. It times what the interface does
between two pictures: the view, its layout and its scene. A screen at 60 Hz leaves 16.7 ms, one at
120 Hz leaves 8.3 ms. In milliseconds, usual and worst of 60 pictures:

| What moves | 10 tabs | 100 tabs | 1,000 tabs |
| --- | ---: | ---: | ---: |
| The list of tabs scrolls | 0.6 / 0.6 | 1.0 / 1.1 | 3.2 / 3.3 |
| The pointer runs over the tabs | 0.6 / 0.7 | 0.9 / 0.9 | 3.2 / 3.3 |
| The sidebar comes back | 0.6 / 1.1 | 0.9 / 1.8 | 3.1 / 4.1 |
| A space is swiped | 1.1 / 1.2 | 1.3 / 1.6 | 3.6 / 3.9 |
| The command bar opens | 0.7 / 1.3 | 1.0 / 2.0 | 3.3 / 6.8 |
| Words are typed in it | 1.0 / 1.4 | 1.6 / 2.0 | 7.2 / 7.7 |
| The window is resized | 0.7 / 0.8 | 1.0 / 1.1 | 3.3 / 3.4 |

Every picture is ready in time at 120 Hz, even with 1,000 tabs. Half of the tabs have a title signed
by their site: finding out what to take out of a title is most of the work with that many.

## What this does not say

- Nothing here was drawn by a graphics card. Its share of the work, and a page whose video or
  WebGL depends on one, have to be measured on a real machine.
- macOS has not been measured.
- Memory and rest are measured once per run: a difference of a few percent means nothing.
- Pages are served by the machine itself: the network, which is that of Chromium, is not measured.
