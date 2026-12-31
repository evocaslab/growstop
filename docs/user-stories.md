# User stories: growstop

Not yet reviewed.

One entry per goal a user reaches with `growstop`, the Given/When/Then lines that confirm it, and the test that proves
each. Status: `built` (every line names a test that exists), `partial`, `planned`, `gap`.

## Index

| Id | Goal | Actor | Status |
| --- | --- | --- | --- |
| US-1 | stop building on a script that is too long | maintainer | built |
| US-2 | start a new tool in the main language | maintainer | built |
| US-3 | fix or split an old script without a fight | developer | built |

## US-1: stop building on a script that is too long

```yaml
schema: 1
id: US-1
actor: maintainer
goal: stop building on a script that is too long
why: a line limit alone is met by trimming lines
status: built
accept:
  - gwt: Given a script past the limit, when a change swaps old code for new logic of the same length, then it is refused.
    test: new_logic_in_an_oversized_script_is_refused_also_at_the_same_length
  - gwt: Given a script past the limit, when a change adds several small functions, then their lines are added up.
    test: new_logic_cut_into_small_functions_is_counted_together
```

## US-2: start a new tool in the main language

```yaml
schema: 1
id: US-2
actor: maintainer
goal: start a new tool in the main language
why: a script that others depend on is hard to replace later
status: built
accept:
  - gwt: Given a new script, when another file calls it, then it is refused, and short glue is not.
    test: a_new_kept_script_is_refused_and_glue_is_not
  - gwt: Given a refused script, when the same change adds an exception for it, then it is still refused.
    test: a_change_cannot_excuse_itself
```

## US-3: fix or split an old script without a fight

```yaml
schema: 1
id: US-3
actor: developer
goal: fix or split an old script without a fight
why: a check that blocks the way out keeps the script as it is
status: built
accept:
  - gwt: Given a script past the limit, when a change fixes it or adds a short call, then it passes.
    test: a_fix_a_call_and_a_reorder_pass
  - gwt: Given a script past the limit, when a part of it moves into a new file, then both files pass.
    test: a_split_passes_and_a_copy_does_not
```
