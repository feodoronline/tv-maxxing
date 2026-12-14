plugins {
    id("com.android.application")
}

android {
    namespace = "dev.tvmaxxing.launcher"
    compileSdk = 37

    defaultConfig {
        applicationId = "dev.tvmaxxing.launcher"
        // Android 8.0: the oldest Android TV still in use; the reference TV runs Android 9.
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.2.0-dev"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        abortOnError = true
        warningsAsErrors = true
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
}
