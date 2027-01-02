# Product

<!-- impeccable:product-schema 1 -->
<!-- Written from the README, the code and the Aurora design system, without an interview. The principles are inferred. Correct what is wrong. -->

## Platform

web

## Users

People who run Apprise and use an AI app such as Claude or Codex. Many have never set up an MCP server.

They come to:

- Have an assistant tell them something in Slack, Discord, email or on their phone.
- Plan a reminder.
- Check that Apprise is up.

## Product Purpose

rapprise lets an AI app send notifications through Apprise. It works when a message arrives where the person reads it, without them setting up that place again.

## Positioning

Apprise already reaches the places people read. rapprise opens all of them to an AI app at once.

## Operating Context

- People meet it in 4 places: the README on GitHub and npm, the list of tools in their AI app, the answers in the chat, and the `rapprise` command.
- Most of its words are read inside another app, in a chat, beside tools of other servers. They have to make sense there on their own.
- With sign-in through Google turned on, people also see a few small sign-in pages. They come from Labby's shared sign-in library, so their look is changed there and not here.

## Capabilities and Constraints

- It needs an Apprise API server, which keeps the destinations and does the sending. rapprise does not replace it.
- It sends messages that other people can read, and a sent message can't be taken back. Deleting a saved configuration or a reminder needs a clear yes.
- Words: notification, message, destination, tag, reminder, tool.

## Brand Commitments

- The name is rapprise, in small letters. Apprise is the separate project that it works with.
- The logo shows one message that goes to many places. Its colors are the same in every theme.
- The look and the wording follow Aurora, the design system of all Dinglebear projects.
- Plain English that someone who never ran a server understands. Whole sentences and sentence case. No emoji.

## Evidence on Hand

- `README.md` has real commands and settings, and `assets/` has the logo and the icons.
- There are no testimonials, user counts or benchmarks. Don't invent any.

## Product Principles

1. Say first what it does for the reader, then how to install it, then the details.
2. Say clearly what can be changed or lost before it happens.
3. A failure says what happened and what to do next.
4. Call things what Apprise calls them, so that people find them again there.

## Accessibility & Inclusion

- Plain English, short sentences, and one idea in each. A technical name gets a short explanation the first time.
- Every picture in the README has a text that says what it shows.
- Color or an icon never says something alone: there is always a word too.
