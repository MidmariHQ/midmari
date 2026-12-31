plugins {
    id("com.android.application") version "9.5.3" apply false
}

// Everything that a build makes is in the target folder of Cargo.
allprojects {
    layout.buildDirectory = rootDir.resolve("../target/android/$name")
}
