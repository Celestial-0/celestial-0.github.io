+++
title = "T3 Shades"
slug = "t3-shades"
weight = 2
description = "An independent community gallery and Bun CLI for T3 Code themes, with agent skills to create a theme from an image or prepare one for review."

[extra]
id = "t3-shades"
legacy_id = "02-t3-shades-community-theme-gallery-registry-cli-for-t3-code"
number = "02"
card_number = "01"
subtitle = "Community Theme Gallery, Registry & CLI for T3 Code"
period = "Dec 2026"
status = "Live gallery · Source v0.0.6"
group = "selected"
category = "themes / developer tools"
image = "images/projects/t3-shades.svg"
image_alt = "T3 Shades concept artwork: theme color palettes and CLI commands to list, validate, and install themes"
primary_link = "gallery"
stack = "TypeScript · Bun · Turborepo · Next.js · React · Tailwind CSS · shadcn/ui · Sharp · GitHub Actions / Pages"
links = [
  { kind = "source", label = "GitHub ↗", url = "https://github.com/Celestial-0/t3-shades" },
  { kind = "gallery", label = "Live gallery ↗", url = "https://celestial-0.github.io/t3-shades/" },
  { kind = "guide", label = "Install guide ↗", url = "https://celestial-0.github.io/t3-shades/install/" },
  { kind = "agents", label = "Agent skills ↗", url = "https://celestial-0.github.io/t3-shades/agents/" },
  { kind = "contribute", label = "Contribute ↗", url = "https://celestial-0.github.io/t3-shades/contribute/" },
]
+++

I built T3 Shades so people can share complete themes for T3 Code. Each of the 12 free Shades in the gallery pairs a dark palette with custom CSS and a wallpaper. You can install one with the Bun CLI or ask your coding agent to create one from an image.

<!-- more -->

## From preview to install

Nine Shades also have a light variant, and four use animated CSS. You can search by author or tag and filter by appearance, wallpaper, animation, or CSS.

I wrote `@t3-shades/core` to validate theme files, CSS, and images for both the gallery build and the CLI. It converts palette colors to OKLCH for previews. The gallery can show [Tsaritsa’s navy palette and wallpaper](https://celestial-0.github.io/t3-shades/shades/tsaritsa/) without running the contributor’s CSS for frosted panels and drifting stars.

Each Shade page offers a ZIP with the original files and credits, a CLI command, and a prompt for your agent. The CLI fetches files from the commit pinned in the registry. Running `t3-shades install tsaritsa --dry-run` checks SHA-256 hashes, validates the theme and wallpaper, and reports which files would change.

Installation preserves local edits by default and can roll back failed writes. You select the Shade separately in T3 Code.

## Creating and sharing a Shade

With `create-t3-shade`, your agent designs a palette around an image you supply. The CLI can validate and install the theme from a local folder without a GitHub account or registry submission.

`contribute-t3-shade` asks for author credits and artwork permissions, validates an existing theme, and drafts a pull request locally. After maintainer approval, GitHub Actions publishes the static Next.js gallery and registry together from the same commit.
