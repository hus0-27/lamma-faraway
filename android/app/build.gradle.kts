plugins { id("com.android.application") version "9.5.3" }

android {
    namespace = "faraway.lamma"
    compileSdk = 37
    buildToolsVersion = "37.0.0"
    ndkVersion = "30.0.16248370"
    defaultConfig {
        applicationId = "faraway.lamma"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += "arm64-v8a" }
    }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}

dependencies {
    // Reads the words on a shared screenshot. The model is inside the app: no picture leaves the phone.
    implementation("com.google.mlkit:text-recognition:16.0.1")
}
