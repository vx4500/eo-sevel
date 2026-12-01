# Modèle de détection de personnes

`yolox_nano.onnx` : YOLOX-Nano de Megvii, entraîné sur COCO (80 classes, la
classe 0 est « personne »), entrée 416 × 416.

- Source : https://github.com/Megvii-BaseDetection/YOLOX/releases/download/0.1.1rc0/yolox_nano.onnx
- Licence : Apache-2.0 (https://github.com/Megvii-BaseDetection/YOLOX/blob/main/LICENSE)
- Taille : 3 659 407 octets
- SHA-256 : c789161ed43c8269fcd4e67c67eeeb4e80c622da2eb296a20bc6007bd18a0b7d

Inclus dans le binaire par `src/detection.rs` (include_bytes!) et exécuté par
la bibliothèque tract-onnx. Entrée : image BGR 0-255 sans normalisation,
réduite sans déformation et calée en haut à gauche, bords gris 114.
