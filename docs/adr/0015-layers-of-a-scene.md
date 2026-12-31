# 0015: A scene is a picture, a movement, and a sound

## Status

accepted

## Decision

A scene names three things that do not know each other: a picture, a movement, and a sound. A scene of the app is a recipe of the three, and a person can change each part. `core` holds the list of movements, and the usual movement of each picture.

## Why

A person wants fireflies over a photo, or snow over the night train. With the movement inside the picture, each pair needs its own code. As three layers, a new movement is one component, and it works with every picture at once.

"As it comes" is saved as such, and not as the name of a movement. So a scene follows its picture, and the usual movement can differ between the dark and the light theme.

The near view of the train and the waves of the northern lights are long strips that are painted to fit one picture. They make no sense on another, so they stay a part of the picture.

## Cost

- A movement cannot know what is in the picture. A lantern can rise in front of a tree.
- The strips of the train and the northern lights cannot move to another picture.
- A pair of a strip and a movement draws more than either one alone, so it is measured too.

## Where

- [Features](../features.md#scenes)
- [Design](../design.md#scenes)
- `crates/core/src/scene.rs`
- `crates/app/src/scenes.rs`
- `crates/app/ui/components/movers.slint`
- `crates/app/ui/components/scene.slint`
