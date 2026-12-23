---
applyTo: '/**'
---

# Writing Instructions

## Say the plain thing

Prefer the concrete word to the abstract one, and the short sentence to the
qualified one. If an explanation needs a term of art to hold together, the
explanation is usually the problem, not the vocabulary.

**No contact clauses ending in a preposition.** Never drop the relative
pronoun and leave the preposition stranded at the end, as in "identities the
machines of a server run with" or "the image a task is pulled from". The reader
reaches the last word before learning how the parts relate. Say who does what
with a verb, or keep the pronoun and put the preposition in front of it.

```python
# correct
"""IAM roles for the machines and the applications of a managed server"""
"""Role the container service uses to pull the image of an application"""

# wrong
"""Identities the machines and the applications of a managed server run with"""
"""Identity the container service pulls an application image with"""
```
