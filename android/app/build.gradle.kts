plugins { id("com.android.application") version "9.5.3" }

// One version for every Lamma: the one in the main Cargo.toml. Android replaces an app only by one
// with a higher number, so 0.2.0 becomes 2000 and 0.10.1 becomes 10001: it goes up as the version does.
val lamma = file("../../Cargo.toml").readLines().first { it.startsWith("version = ") }.split('"')[1]
val (major, minor, patch) = lamma.split('.').map { it.toInt() }

android {
    namespace = "faraway.lamma"
    compileSdk = 37
    buildToolsVersion = "37.0.0"
    ndkVersion = "30.0.16248370"
    defaultConfig {
        applicationId = "faraway.lamma"
        minSdk = 26
        targetSdk = 37
        versionCode = major * 1_000_000 + minor * 1000 + patch
        versionName = lamma
        ndk { abiFilters += "arm64-v8a" }
    }
    // The one to try things with stands beside the real Lamma, as "Lamma test", with data of its own.
    buildTypes { getByName("debug") { applicationIdSuffix = ".test" } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

dependencies {
    // FileProvider only: hands a downloaded update to Android's installer.
    implementation("androidx.core:core:1.9.0")
}
