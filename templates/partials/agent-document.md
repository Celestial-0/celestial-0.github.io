{%- import "macros/agent-markdown.html" as agent -%}
{%- set home = get_section(path="_index.md") -%}
{%- set home_url = get_url(path="/", trailing_slash=true) -%}
# {{ home.extra.name }}

> {{ home.description }}

- Portfolio: {{ home_url }}
- Markdown reader: {{ get_url(path="agent", trailing_slash=true) }}
- Raw Markdown: {{ get_url(path="llms-full.txt") }}

This document contains the full authored portfolio, including deprecated projects and detail-page content. Research status is stated per entry; a portfolio page does not imply peer review or completed experiments. Writing entries are summaries linking to external articles.

{{ agent::body(entry=home) }}
{% for item in home.extra.navigation %}
## {{ item.label }}
{% if item.id == "about" %}
{% set entry = get_page(path="about.md") -%}
- Role: {{ entry.extra.role }}
- Location: {{ entry.extra.location }}

{{ agent::body(entry=entry) }}
{% elif item.id == "products" %}
{% set entry = get_page(path="products.md") -%}
### {{ entry.title }}

- Status: {{ entry.extra.status }}
- Website: {{ entry.extra.url }}
- Stack: {{ entry.extra.stack }}

{{ agent::body(entry=entry) }}
{% elif item.id == "experience" %}
{% set collection = get_section(path="experience/_index.md") -%}
Period: {{ collection.extra.period }}

{{ agent::body(entry=collection) }}
{% for path in collection.extra.entries %}
{% set entry = get_page(path=path) -%}
### {{ entry.title }}

- Employer: {{ entry.extra.employer }}
- Role: {{ entry.extra.role }}
- Period: {{ entry.extra.period }}
- Location: {{ entry.extra.location }}
{% if entry.extra.supervisor %}- Supervisor: {{ entry.extra.supervisor }}
{% endif %}
{{ agent::body(entry=entry) }}
{% endfor %}
{% elif item.id == "projects" %}
{% set collection = get_section(path="projects/_index.md") -%}
{{ collection.description }}

Collection: {{ collection.permalink }}

{{ agent::body(entry=collection) }}
{% for entry in collection.pages %}
### {{ entry.title }} — {{ entry.extra.subtitle }}

- Group: {{ entry.extra.group | capitalize }}
- Category: {{ entry.extra.category }}
- Period: {{ entry.extra.period }}
{% if entry.extra.status %}- Status: {{ entry.extra.status }}
{% endif %}- Description: {{ entry.description }}
- Stack: {{ entry.extra.stack }}
- Detail page: {{ entry.permalink }}
{% for link in entry.extra.links %}- {{ link.label }}: {{ link.url }}
{% endfor %}
{{ agent::body(entry=entry) }}
{% endfor %}
{% elif item.id == "skills" %}
{% set entry = get_page(path="skills.md") -%}
{% for group in entry.extra.groups %}
### {{ group.name }}

{{ group.headline }}

- Core: {{ group.core | join(sep=", ") }}
- Familiar: {{ group.familiar | join(sep=", ") }}
{% endfor %}
{{ agent::body(entry=entry) }}
{% elif item.id == "orchestration" %}
{% set entry = get_page(path="orchestration.md") -%}
Status: {{ entry.extra.status }}

{{ agent::body(entry=entry) }}

### {{ entry.extra.rules_label | capitalize }}
{% for rule in entry.extra.rules -%}
- **{{ rule.title }}:** {{ agent::body(markdown=rule.body) }}
{% endfor %}
### {{ entry.extra.cstacked_title }}

{{ agent::body(markdown=entry.extra.cstacked_body) }}

### {{ entry.extra.tools_label | capitalize }}
{% for tool in entry.extra.tools -%}
- [{{ tool.title }}]({{ tool.url }}): {{ tool.description }}
{% endfor %}
{% elif item.id == "research" %}
{% set collection = get_section(path="research/_index.md") -%}
{{ collection.description }}

Collection: {{ collection.permalink }}

{{ agent::body(entry=collection) }}
{% for entry in collection.pages %}
### {{ entry.title }} — {{ entry.extra.subtitle }}

- Status: {{ entry.extra.status }}
- Period: {{ entry.extra.period }}
- Description: {{ entry.description }}
- Detail page: {{ entry.permalink }}

{{ agent::body(entry=entry) }}
{% if entry.extra.claim_example is defined %}
{% set example = entry.extra.claim_example -%}
#### Example: {{ example.question }}

{{ example.description }}
{% for memory in example.memories -%}
- **{{ memory.city }}:** “{{ memory.quote }}” Source: {{ memory.source }}. Validity: {{ memory.validity }}.
{% endfor %}
{% endif %}
{% endfor %}
{% elif item.id == "blogs" %}
{% set collection = get_section(path="writing/_index.md") -%}
{{ collection.extra.intro }}

{{ agent::body(entry=collection) }}
{% for path in collection.extra.entries %}
{% set entry = get_page(path=path) -%}
### {{ entry.title }}

- Period: {{ entry.extra.period }}
- Article: {{ entry.extra.url }}

{{ agent::body(entry=entry) }}
{% endfor %}
{% elif item.id == "background" %}
{% set entry = get_page(path="background.md") -%}
{% for group in entry.extra.groups %}
### {{ group.title }}

{{ agent::body(markdown=group.body) }}
{% endfor %}
{{ agent::body(entry=entry) }}
{% elif item.id == "contact" %}
{% set entry = get_page(path="contact.md") -%}
{{ agent::body(entry=entry) }}
{% for group in entry.extra.groups %}
### {{ group.label }}

{% for contact in entry.extra.contacts | filter(attribute="group", value=group.id) | sort(attribute="order") -%}
- **{{ contact.label }}{% if contact.classification is defined %} ({{ contact.classification }}){% endif %}:** [{{ contact.handle }}]({{ contact.address }})
{% endfor %}
{% endfor %}
{% endif %}
{% endfor %}
