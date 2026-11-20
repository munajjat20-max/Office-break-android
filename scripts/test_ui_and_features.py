#!/usr/bin/env python3
import http.server
import socketserver
import threading
import time
from pathlib import Path
from selenium import webdriver
from selenium.webdriver.chrome.options import Options
from selenium.webdriver.common.by import By

PORT = 8991
DIRECTORY = Path("/working_dir/c_86745e9ed7b340a2/office-break")


# replaced
#
#

#
#


def run_tests():
    server = socketserver.TCPServer(("127.0.0.1", PORT), lambda *a, **kw: http.server.SimpleHTTPRequestHandler(*a, directory="/working_dir/c_86745e9ed7b340a2/office-break", **kw))
    st = threading.Thread(target=server.serve_forever, daemon=True)
    st.start()
    print(f"Server started on port {PORT}")

    chrome_options = Options()
    chrome_options.add_argument("--headless=new")
    chrome_options.add_argument("--no-sandbox")
    chrome_options.add_argument("--disable-dev-shm-usage")
    chrome_options.add_argument("--disable-gpu")
    chrome_options.add_argument("--window-size=390,844")

    driver = webdriver.Chrome(options=chrome_options)
    try:
        url = f"http://127.0.0.1:{PORT}/index.html"
        driver.get(url)
        time.sleep(1.5)

        title = driver.title
        print(f"Page title: {title}")
        assert "Office Break" in title, f"Unexpected title: {title}"

        # 1. Check Hub UI elements
        brand = driver.find_element(By.CLASS_NAME, "ob-brand-title").text
        print(f"Brand title: {brand}")
        assert "Office Break" in brand

        # 2. Check Settings Modal & AutoSave toggle
        settings_btn = driver.find_element(By.ID, "ob-btn-settings")
        settings_btn.click()
        time.sleep(0.3)
        settings_modal = driver.find_element(By.ID, "ob-settings-modal")
        assert "hidden" not in settings_modal.get_attribute("class")
        print("Settings modal opened successfully")

        autosave_toggle = driver.find_element(By.ID, "ob-toggle-autosave-input")
        assert autosave_toggle.is_selected(), "AutoSave should default to checked"
        print("AutoSave toggle is checked by default")

        # Toggle AutoSave in settings
        driver.execute_script("document.getElementById('ob-toggle-autosave-input').click();")
        time.sleep(0.2)
        assert not autosave_toggle.is_selected(), "AutoSave should now be unchecked"
        print("AutoSave toggle toggled to unchecked")

        # Toggle back to checked
        driver.execute_script("document.getElementById('ob-toggle-autosave-input').click();")
        time.sleep(0.2)
        assert autosave_toggle.is_selected()
        print("AutoSave toggle toggled back to checked")

        # Close settings
        close_settings = driver.find_element(By.ID, "ob-btn-close-settings")
        close_settings.click()
        time.sleep(0.3)
        assert "hidden" in settings_modal.get_attribute("class")
        print("Settings modal closed successfully")

        # 3. Create a new Doc Break project
        create_btn = driver.find_element(By.ID, "ob-btn-create-modal")
        create_btn.click()
        time.sleep(0.3)
        new_doc_btn = driver.find_element(By.ID, "ob-tile-new-doc")
        new_doc_btn.click()
        time.sleep(1.0)

        # Verify Editor Shell is visible
        editor_shell = driver.find_element(By.ID, "ob-editor-shell")
        assert "hidden" not in editor_shell.get_attribute("class")
        print("Editor shell mounted successfully for Doc Break")

        # Check Suite Bar buttons
        auto_save_btn = driver.find_element(By.ID, "ob-editor-btn-autosave")
        draw_btn = driver.find_element(By.ID, "ob-editor-btn-draw")
        picture_btn = driver.find_element(By.ID, "ob-editor-btn-picture")
        picsize_btn = driver.find_element(By.ID, "ob-editor-btn-picsize")

        assert auto_save_btn.is_displayed()
        assert draw_btn.is_displayed(), "Draw button MUST be displayed in Doc Break"
        assert picture_btn.is_displayed(), "Picture button MUST be displayed"
        assert picsize_btn.is_displayed(), "Picture Size button MUST be displayed"
        print("All Suite Bar buttons (AutoSave, Draw, Picture, Size) verified visible in Doc Break")

        # Test Draw Mode toggle
        draw_btn.click()
        time.sleep(0.3)
        draw_badge = driver.find_element(By.ID, "ob-draw-badge").text
        print(f"Draw button badge after click: {draw_badge}")
        assert "Draw" in draw_badge

        # Test Picture Sizer opening
        picsize_btn.click()
        time.sleep(0.3)
        pic_sizer = driver.find_element(By.ID, "ob-pic-sizer")
        assert "hidden" not in pic_sizer.get_attribute("class"), "Picture Sizer should be visible"
        print("Picture Sizer toolbar opened successfully")

        # Test Picture Sizer preset 50%
        btn_50 = driver.find_element(By.CSS_SELECTOR, '.ob-pic-preset-btn[data-scale="50"]')
        btn_50.click()
        time.sleep(0.2)
        scale_val = driver.find_element(By.ID, "ob-pic-scale-val").text
        print(f"Scale value after clicking 50%: {scale_val}")
        assert scale_val == "50%", f"Expected 50%, got {scale_val}"

        # Close Picture Sizer
        close_picsizer = driver.find_element(By.ID, "ob-btn-close-picsizer")
        close_picsizer.click()
        time.sleep(0.3)
        assert "hidden" in pic_sizer.get_attribute("class"), "Picture Sizer should be hidden"
        print("Picture Sizer closed successfully")

        # Return to Hub
        back_btn = driver.find_element(By.ID, "ob-btn-back-hub")
        back_btn.click()
        time.sleep(0.6)
        assert "hidden" in editor_shell.get_attribute("class")
        print("Returned to Hub from Doc Break")

        # 4. Open Slide Break (PowerPoint)
        create_btn.click()
        time.sleep(0.3)
        new_slide_btn = driver.find_element(By.ID, "ob-tile-new-slide")
        new_slide_btn.click()
        time.sleep(1.0)

        assert "hidden" not in editor_shell.get_attribute("class")
        badge = driver.find_element(By.ID, "ob-active-app-badge").text
        print(f"Active App Badge for Slide Break: {badge}")
        assert "Slide Break" in badge

        # Verify Draw button is HIDDEN in Slide Break
        draw_btn = driver.find_element(By.ID, "ob-editor-btn-draw")
        assert not draw_btn.is_displayed(), "Draw button MUST be hidden in Slide Break"
        # Picture and Size buttons MUST be visible in Slide Break
        assert picture_btn.is_displayed()
        assert picsize_btn.is_displayed()
        assert auto_save_btn.is_displayed()
        print("Slide Break buttons verified (Draw hidden, Picture/Size/AutoSave visible)")

        # Return to Hub
        back_btn.click()
        time.sleep(0.6)
        assert "hidden" in editor_shell.get_attribute("class")
        print("Returned to Hub from Slide Break")

        # 5. Open Eclipse Break (Excel)
        create_btn.click()
        time.sleep(0.3)
        new_sheet_btn = driver.find_element(By.ID, "ob-tile-new-sheet")
        new_sheet_btn.click()
        time.sleep(1.0)

        assert "hidden" not in editor_shell.get_attribute("class")
        badge = driver.find_element(By.ID, "ob-active-app-badge").text
        print(f"Active App Badge for Eclipse Break: {badge}")
        assert "Eclipse Break" in badge

        # Verify Draw button is HIDDEN in Eclipse Break, Picture and Size are visible
        assert not draw_btn.is_displayed()
        assert picture_btn.is_displayed()
        assert picsize_btn.is_displayed()
        assert auto_save_btn.is_displayed()
        print("Eclipse Break buttons verified (Draw hidden, Picture/Size/AutoSave visible)")

        back_btn.click()
        time.sleep(0.6)
        print("Returned to Hub from Eclipse Break")

        # 6. Test on Tablet viewport (1280x800)
        driver.set_window_size(1280, 800)
        time.sleep(0.5)
        sidebar = driver.find_element(By.ID, "ob-sidebar")
        assert sidebar.is_displayed(), "Sidebar should be visible on tablet"
        print("Tablet dual-pane layout verified")

        print("ALL HEADLESS CHROMIUM INTEGRATION TESTS PASSED!")

    finally:
        driver.quit()
        server.shutdown()


if __name__ == "__main__":
    run_tests()
