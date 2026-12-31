plugins {
    id("com.android.application")
}

// Cargo.toml holds the one version of the app.
val version = Regex("""\[workspace\.package]\s+version = "(\d+)\.(\d+)\.(\d+)"""")
    .find(providers.fileContents(layout.projectDirectory.file("../../Cargo.toml")).asText.get())!!
    .destructured

android {
    namespace = "com.midmari.app"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.midmari.app"
        // The oldest Android that Slint runs on. scripts/android.sh has the same number.
        minSdk = 26
        targetSdk = 36
        val (major, minor, patch) = version
        versionName = "$major.$minor.$patch"
        versionCode = major.toInt() * 10000 + minor.toInt() * 100 + patch.toInt()
        ndk { abiFilters += "arm64-v8a" }
    }

    // scripts/android.sh puts the library of Rust here.
    sourceSets["main"].jniLibs.directories.add("../../target/android/libs")
    // The Java part of the Bluetooth library. scripts/android.sh finds it in the version that Cargo.lock names.
    sourceSets["main"].java.directories.add(providers.gradleProperty("btleplug").get() + "/src/droidplug/java/src/main/java")
}
