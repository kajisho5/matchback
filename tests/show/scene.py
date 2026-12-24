import ctypes, os
import cv2
import numpy as np
import world as w
_lib = ctypes.CDLL(os.path.join(os.path.dirname(os.path.abspath(__file__)), "libscene.so"))
_lib.render.argtypes = [ctypes.c_int, ctypes.c_double, ctypes.c_int, ctypes.c_int, ctypes.c_void_p, ctypes.c_uint32]
STRIP, BLOCK, X0 = 14, 12, 16            # 印の帯の高さ、1個の幅、左端（640x360での値）


def frame(cam, j):
    out = np.empty((w.LOW_H, w.LOW_W, 3), np.uint8)
    _lib.render(cam, w.shot_time(cam, j), w.LOW_W, w.LOW_H, out.ctypes.data, (cam * 100003 + j * 7) & 0xFFFFFFFF)
    return out


def stamp(img, kind, cam, idx, text, bottom):
    """印と文字の帯を入れる。元素材は上、ATEM側は下。合わせる処理はこの帯を切り落として見る。"""
    y = w.LOW_H - STRIP if bottom else 0
    img[y:y + STRIP] = 0
    for i, b in enumerate(w.bits(kind, cam, idx)):
        img[y + 1:y + STRIP - 1, X0 + i * BLOCK:X0 + (i + 1) * BLOCK] = 255 if b else 0
    cv2.putText(img, text, (X0 + 24 * BLOCK + 14, y + STRIP - 4), cv2.FONT_HERSHEY_SIMPLEX, .36, (255, 255, 255), 1, cv2.LINE_AA)
    return img


def hdmi(img, cam):
    """HDMIの出力は、録画とは少し見た目が違う（モニター用の色など）。"""
    return cv2.LUT(img, _LUT[cam])


_x = np.arange(256) / 255
_LUT = {1: np.uint8(255 * _x ** .93), 2: np.uint8(255 * _x ** 1.08), 4: np.uint8(255 * (_x * .94 + .03)),
        3: np.uint8(255 * np.clip((1 / (1 + np.exp(-7 * (_x - .38))) - .065) / .87, 0, 1))}


def iso(cam, k):
    return hdmi(frame(cam, w.seen(cam, k)), cam)
