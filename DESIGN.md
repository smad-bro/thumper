---
name: Thumper
description: A personal dashboard for Google Health access and agent activity.
colors:
  canvas: "#000"
  ink: "#f0f3ff"
  dim: "#a4abc2"
  surface: "#10121a"
  line: "#242734"
  lime: "#c2fb48"
  mint: "#40e4cb"
  periwinkle: "#82a9ff"
  accent: "#81bcff"
  alert: "#ffac98"
  control: "#1b1e2a"
  control-hover: "#292e40"
  primary-ink: "#111607"
  lime-hover: "#d6ff87"
  danger: "#2c1917"
  selected: "#222637"
typography:
  headline:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Helvetica Neue", Arial, sans-serif'
    fontSize: "clamp(32px, 3.2vw, 43px)"
    fontWeight: 500
    lineHeight: 1.15
    letterSpacing: "-.04em"
  title:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Helvetica Neue", Arial, sans-serif'
    fontSize: "26px"
    fontWeight: 500
    lineHeight: 1.15
    letterSpacing: "-.04em"
  body:
    fontFamily: '-apple-system, BlinkMacSystemFont, "Helvetica Neue", Arial, sans-serif'
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.55
    letterSpacing: "-.016em"
  code:
    fontFamily: 'ui-monospace, "SFMono-Regular", monospace'
    fontSize: "14px"
    lineHeight: 1.55
    letterSpacing: "-.035em"
rounded: {field: "13px", pill: "50px", circle: "50%"}
spacing: {tight: "8px", row: "12px", section: "20px"}
components:
  button-primary: {backgroundColor: "{colors.lime}", textColor: "{colors.primary-ink}", rounded: "{rounded.pill}", padding: "11px 19px"}
  button-primary-hover: {backgroundColor: "{colors.lime-hover}", textColor: "#050900"}
  button-secondary: {backgroundColor: "{colors.control}", textColor: "{colors.ink}", rounded: "{rounded.pill}", padding: "11px 19px"}
  button-secondary-hover: {backgroundColor: "{colors.control-hover}"}
  button-danger: {backgroundColor: "{colors.danger}", textColor: "{colors.alert}", rounded: "{rounded.pill}"}
  button-quiet: {textColor: "{colors.dim}", padding: "6px 0 6px 10px"}
  field: {backgroundColor: "{colors.surface}", textColor: "{colors.ink}", rounded: "{rounded.field}", padding: "12px 14px"}
  nav-current: {backgroundColor: "{colors.selected}", textColor: "{colors.ink}"}
  switch-current: {backgroundColor: "{colors.ink}", textColor: "{colors.surface}", rounded: "40px", padding: "6px 15px"}
  agent-icon: {backgroundColor: "{colors.surface}", rounded: "{rounded.circle}", size: "44px"}
---

# Thumper design system

## Overview

**Creative North Star — “Personal connections directory”**

Overview shows which agents received health data and which connections need attention. Use the same date range for the agent list and the request chart. Keep individual readings off this page.

Thin lines on black keep each entry distinct. Pale names lead each row, with muted text for times and access summaries. Arrows open a page. Chevrons reveal details in place.

**Key characteristics**

- A selectable request chart beside recent agent activity.
- Visible status text beside each connection.
- Separate forms for personal details and each agent’s access.

## Colors

Lime marks the pulse, primary action and granted permissions. Sky blue marks links and keyboard focus. Coral calls attention to errors and destructive controls. Use pale ink for names and values, muted slate for context and charcoal for inputs.

**The sharing rule.** Use teal for confirmed health data sharing. Keep connection checks and profile requests in muted text. Pair coral warnings with a reason and a link to the relevant task.

## Typography

Use the system sans serif for instructions and headings. Keep headings medium weight with tight tracking. Use tabular numerals for counts and times. Overview uses a section heading for total requests. Reports gives that total the lightest weight (250) and largest size (68–92px). Use monospace for code and copyable values.

## Layout

Center the header and content within 1060px. On Overview, place Google Health status and any pending setup or warnings above the agent list and chart. Give the list slightly more width and stack it first on phones. Use equal columns for Reports, Profile and individual agents. Limit the two-step connection guide to 950px and single-column forms to 580px.

At 850px and below, stack the columns with 20px side margins and a 560px content limit. Move navigation from the header to the bottom, clear of the device safe area. At 420px and below, reduce key icons to 37px and section headings to 24px.

## Elevation & Depth

Separate flat rows with fine rules. The fine contours beneath the lime request line are shading. The three-branch artwork on the sign-in and initial Google Health screens is decorative. Navigation alone uses a shadow, with a translucent backdrop on small screens.

## Shapes

Use pill buttons, rounded rectangular fields and circular icon backgrounds. Keep row edges straight. Draw icons with rounded stroke ends and joins.

## Components

- **Actions.** Use lime for the next setup step and slate for Copy or Test connection. Keep buttons at least 44px tall. A press scales them to 98%. Keyboard focus uses a blue 2px outline with a 4px offset.
- **Fields.** Put a visible label above each field. Pair read-only values with Copy. Increase copyable text to 16px on narrow screens.
- **Navigation.** Pair icons with Overview, Reports, Agents, Profile and Health. Highlight the current section in slate, including on its detail pages. Place labels beneath icons on mobile.
- **Agent rows.** Lead with the app mark and name. On Overview, rank by most recent health data shared, then last request. Show four rows before “View all”. The Agents page adds permission summaries and links to individual settings.
- **Activity.** Plot seven daily totals or six five-day totals. Select the latest interval initially. Support keyboard and pointer selection and show complete, partial and failed counts below. Distinguish an empty period from unavailable activity.
- **Setup.** Group apps by sign-in method and platform. Selecting a row opens the guide inside Thumper. Step 1 provides instructions and an app launch or manual setup. Step 2 shows permissions and verification status. After verification, replace “Test connection” with “Save agent” and change the launch action to slate. Keep expiry and cancellation visible.
- **Profile.** “Save profile” updates optional personal details. “Who can see this?” lists the fields each agent can read and links to that agent’s settings.
- **Permissions.** “Save access” applies to one agent. Reuse the same checkbox groups during setup. Separate personal context from health access. Show categories only when daily readings or baseline comparisons are selected.
- **Reports.** Use a pale selected segment for Usage or Data updates and for the 7- or 30-day range. Plot daily requests in lime, today’s bar in mint and zeros as dots. Keep exact counts in Daily totals. Agent rows filter usage and tool rows expand. Data updates pairs the latest readings with separate timestamps for checks, edits and requests.

## Do's and Don'ts

- **Do** keep unfinished connections under “Finish setup” until the owner saves them.
- **Do** show a prompt to add an agent when the directory is empty.
- **Don't** infer a live connection from past key use. Show the Google Health check separately.
- **Don't** repeat an API key after the one-time setup screen.
