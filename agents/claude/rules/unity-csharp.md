---
paths:
  - "**/*.cs"
---

# Unity C#

## Structure

- Keep logic in plain C# classes. A MonoBehaviour connects them to the scene and does little else.
- Config lives in ScriptableObjects. Treat them as read-only at runtime, because edits survive Play Mode in the Editor.
- One type per file. Namespaces follow folders. Each module has its own asmdef.

## Performance

- Nothing in `Update`, `LateUpdate` or `FixedUpdate` allocates: no LINQ, closures, string building or `new` collections.
- Cache `GetComponent` and `Camera.main`.
- Release every Addressables handle you load.
- Profile on a device before optimising.

## Check first when debugging

- Order of `Awake`, `OnEnable` and `Start` across objects.
- Events subscribed in `OnEnable` and never removed in `OnDisable`.
- UniTask or coroutines that outlive their object. Pass a cancellation token.
- Tweens that still run after the target is destroyed.

## Before saying it is done

- The project compiles and the Editor console has no new errors.
- Test names read `Method_Condition_Result`.
- Save a new scene to disk right after creating it.
