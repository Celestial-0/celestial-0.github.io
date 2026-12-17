+++
title = "TrueFare"
slug = "truefare"
weight = 6
description = "Deprecated real-time fare-bidding and ride-hailing work, retained for reference with its source and beta release."

[extra]
id = "truefare"
legacy_id = "truefare-full-stack-real-time-ride-hailing-platform"
number = ""
card_number = ""
subtitle = "Full-Stack Real-Time Ride-Hailing Platform"
period = "Aug 2025"
status = "Deprecated"
group = "deprecated"
category = "mobile / real-time"
image = "images/projects/truefare.svg"
image_alt = "TrueFare system overview: a rider request, live driver bids, and location synchronization"
primary_link = "source"
stack = "React Native (Expo) · TypeScript · WebSocket · Node.js · MongoDB · Socket.io · Express · Zod"
links = [
  { kind = "source", label = "GitHub ↗", url = "https://github.com/Celestial-0/TrueFare" },
  { kind = "releases", label = "Releases ↗", url = "https://github.com/Celestial-0/TrueFare/releases/tag/v0.2.1-beta" },
]
+++

Built a real-time fare-bidding and ride-hailing system using WebSockets for live driver-rider messaging and sub-500ms geolocation synchronization under concurrent load.

- **Metrics:** 100+ concurrent users · <500ms sync latency · live fare bidding
