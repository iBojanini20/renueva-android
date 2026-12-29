import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.serialization)
}

// Nada de esto va en el repositorio: la dirección que recibe los informes y la firma.
//   informes.url   dirección https del receptor (ver android/informes/)
//   firma          ruta de un .properties con storeFile, storePassword, keyAlias y keyPassword
val locales = Properties().apply {
    rootProject.file("local.properties").takeIf { it.exists() }?.inputStream()?.use { load(it) }
}
val firma = locales.getProperty("firma")?.let { ruta -> Properties().apply { file(ruta).inputStream().use { load(it) } } }

android {
    namespace = "com.renueva.aligerar"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.renueva.aligerar"
        minSdk = 26
        targetSdk = 34
        versionCode = 3
        versionName = "0.2.1"
        buildConfigField("String", "INFORMES_URL", "\"${locales.getProperty("informes.url", "")}\"")
    }

    signingConfigs {
        if (firma != null) create("publicar") {
            storeFile = file(firma.getProperty("storeFile"))
            storePassword = firma.getProperty("storePassword")
            keyAlias = firma.getProperty("keyAlias")
            keyPassword = firma.getProperty("keyPassword")
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("publicar")
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    kotlinOptions {
        jvmTarget = "11"
    }
    buildFeatures {
        compose = true
    }
    composeOptions {
        // La cadena corre sobre JDK 11 / AGP 7.4; Compose se activa con el compilador, no con plugin.
        kotlinCompilerExtensionVersion = libs.versions.composeCompiler.get()
    }
    packagingOptions {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.ui)
    implementation(libs.androidx.ui.graphics)
    implementation(libs.androidx.ui.tooling.preview)
    implementation(libs.androidx.material3)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.shizuku.api)
    implementation(libs.shizuku.provider)

    debugImplementation(libs.androidx.ui.tooling)

    testImplementation(libs.junit)
}
