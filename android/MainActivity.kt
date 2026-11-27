package dev.dioxus.main

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.view.ViewGroup.LayoutParams
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

typealias BuildConfig = com.meralcotracker.app.BuildConfig

class MainActivity : WryActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val cover = FrameLayout(this)
        cover.setBackgroundColor(Color.parseColor("#F6F1E8"))

        val column = LinearLayout(this)
        column.orientation = LinearLayout.VERTICAL
        column.gravity = Gravity.CENTER_HORIZONTAL

        val icon = ImageView(this)
        val size = (108 * resources.displayMetrics.density).toInt()
        val launcher = packageManager.getApplicationIcon(packageName)
        val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        launcher.setBounds(0, 0, size, size)
        launcher.draw(canvas)
        icon.setImageBitmap(bitmap)
        column.addView(icon, LinearLayout.LayoutParams(size, size))

        val title = TextView(this)
        title.text = "Meralco Tracker"
        title.setTextColor(Color.parseColor("#241910"))
        title.textSize = 22f
        title.gravity = Gravity.CENTER
        val titleParams = LinearLayout.LayoutParams(
            LayoutParams.WRAP_CONTENT,
            LayoutParams.WRAP_CONTENT,
        )
        titleParams.topMargin = (18 * resources.displayMetrics.density).toInt()
        column.addView(title, titleParams)

        cover.addView(
            column,
            FrameLayout.LayoutParams(
                LayoutParams.WRAP_CONTENT,
                LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            ),
        )
        addContentView(
            cover,
            LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT),
        )
        cover.postDelayed({
            cover.animate().alpha(0f).setDuration(220).withEndAction {
                (cover.parent as? ViewGroup)?.removeView(cover)
            }
        }, SPLASH_MS)
    }

    companion object {
        private const val SPLASH_MS = 2000L
    }
}
