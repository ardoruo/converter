#!/bin/bash

# Ardor-UO 轉換器互動式選單腳本
# 提供圖形化 CLI 介面，支援所有 ardor-converter 命令

set -e

# 工具路徑
BIN_DEBUG="./target/debug/ardor-converter"
BIN_RELEASE="./target/release/ardor-converter"

if [ -f "$BIN_RELEASE" ]; then
    BIN="$BIN_RELEASE"
elif [ -f "$BIN_DEBUG" ]; then
    BIN="$BIN_DEBUG"
else
    echo "錯誤：找不到 ardor-converter 二進制檔案。請先執行 cargo build。"
    exit 1
fi

echo "========================================"
echo "   Ardor-UO 資源轉換器互動式選單"
echo "========================================"
echo ""

# 預設參數（可根據需要修改）
DEFAULT_INPUT_DIR="/Users/lai/Game/Ultima Online Classic"
DEFAULT_OUTPUT_DIR="./output"
DEFAULT_COMPRESSION="none"
DEFAULT_LEVEL=3

# 確保輸出目錄存在
mkdir -p "$DEFAULT_OUTPUT_DIR"

# 主選單
PS3="請選擇要執行的命令 (輸入數字): "
options=("convert - 轉換單一檔案" \
         "batch - 批次轉換目錄" \
         "verify - 驗證轉換結果" \
         "info - 顯示 RPX 檔案資訊" \
         "package - 轉換整合資源包" \
         "退出")

select opt in "${options[@]}"
do
    case $REPLY in
        1)  # convert
            echo ""
            echo ">>> 轉換單一檔案"
            read -p "輸入檔案路徑 [預設: $DEFAULT_INPUT_DIR/map0LegacyMUL.uop]: " input_file
            input_file=${input_file:-"$DEFAULT_INPUT_DIR/map0LegacyMUL.uop"}
            read -p "輸出檔案路徑 [預設: $DEFAULT_OUTPUT_DIR/map.rpx]: " output_file
            output_file=${output_file:-"$DEFAULT_OUTPUT_DIR/map.rpx"}
            read -p "資源類型 (map/static/attribute/lang) [預設: map]: " resource_type
            resource_type=${resource_type:-map}
            read -p "壓縮演算法 (none/zstd) [預設: $DEFAULT_COMPRESSION]: " compression
            compression=${compression:-$DEFAULT_COMPRESSION}
            read -p "壓縮等級 (0-22) [預設: $DEFAULT_LEVEL]: " compression_level
            compression_level=${compression_level:-$DEFAULT_LEVEL}
            echo "執行命令: $BIN convert --input \"$input_file\" --output \"$output_file\" --resource-type $resource_type --compression $compression --compression-level $compression_level"
            $BIN convert --input "$input_file" --output "$output_file" --resource-type "$resource_type" --compression "$compression" --compression-level "$compression_level"
            break
            ;;
        2)  # batch
            echo ""
            echo ">>> 批次轉換目錄"
            read -p "輸入目錄 [預設: $DEFAULT_INPUT_DIR]: " input_dir
            input_dir=${input_dir:-$DEFAULT_INPUT_DIR}
            read -p "輸出目錄 [預設: $DEFAULT_OUTPUT_DIR]: " output_dir
            output_dir=${output_dir:-$DEFAULT_OUTPUT_DIR}
            read -p "資源類型 (map/static/attribute/lang) [預設: map]: " resource_type
            resource_type=${resource_type:-map}
            read -p "壓縮演算法 (none/zstd) [預設: $DEFAULT_COMPRESSION]: " compression
            compression=${compression:-$DEFAULT_COMPRESSION}
            read -p "壓縮等級 (0-22) [預設: $DEFAULT_LEVEL]: " compression_level
            compression_level=${compression_level:-$DEFAULT_LEVEL}
            echo "執行命令: $BIN batch --input-dir \"$input_dir\" --output-dir \"$output_dir\" --resource-type $resource_type --compression $compression --compression-level $compression_level"
            $BIN batch --input-dir "$input_dir" --output-dir "$output_dir" --resource-type "$resource_type" --compression "$compression" --compression-level "$compression_level"
            break
            ;;
        3)  # verify
            echo ""
            echo ">>> 驗證轉換結果"
            read -p "原始檔案路徑 [預設: $DEFAULT_INPUT_DIR/map0LegacyMUL.uop]: " original_file
            original_file=${original_file:-"$DEFAULT_INPUT_DIR/map0LegacyMUL.uop"}
            read -p "轉換後檔案路徑 [預設: $DEFAULT_OUTPUT_DIR/map.rpx]: " converted_file
            converted_file=${converted_file:-"$DEFAULT_OUTPUT_DIR/map.rpx"}
            read -p "資源類型 (map/static/attribute/lang) [預設: map]: " resource_type
            resource_type=${resource_type:-map}
            echo "執行命令: $BIN verify --original \"$original_file\" --converted \"$converted_file\" --resource-type $resource_type"
            $BIN verify --original "$original_file" --converted "$converted_file" --resource-type "$resource_type"
            break
            ;;
        4)  # info
            echo ""
            echo ">>> 顯示 RPX 檔案資訊"
            read -p "RPX 檔案路徑 [預設: $DEFAULT_OUTPUT_DIR/map.rpx]: " info_file
            info_file=${info_file:-"$DEFAULT_OUTPUT_DIR/map.rpx"}
            echo "執行命令: $BIN info --file \"$info_file\""
            $BIN info --file "$info_file"
            break
            ;;
        5)  # package
            echo ""
            echo ">>> 轉換整合資源包"
            echo "可選的包類型:"
            echo "  1) world-map     世界地圖包"
            echo "  2) physics-traits 物理特徵包"
            echo "  3) mob-registry  生物註冊包"
            echo "  4) string-table  字串表包"
            read -p "選擇包類型 (1-4) [預設: 1]: " package_choice
            case $package_choice in
                2) package_type="physics-traits" ;;
                3) package_type="mob-registry" ;;
                4) package_type="string-table" ;;
                *) package_type="world-map" ;;
            esac
            read -p "輸入目錄 [預設: $DEFAULT_INPUT_DIR]: " input_dir
            input_dir=${input_dir:-$DEFAULT_INPUT_DIR}
            read -p "輸出檔案路徑 [預設: $DEFAULT_OUTPUT_DIR/$package_type.rpx]: " output_file
            output_file=${output_file:-"$DEFAULT_OUTPUT_DIR/$package_type.rpx"}
            read -p "壓縮演算法 (none/zstd) [預設: $DEFAULT_COMPRESSION]: " compression
            compression=${compression:-$DEFAULT_COMPRESSION}
            read -p "壓縮等級 (0-22) [預設: $DEFAULT_LEVEL]: " compression_level
            compression_level=${compression_level:-$DEFAULT_LEVEL}
            echo "執行命令: $BIN package --package-type $package_type --input-dir \"$input_dir\" --output \"$output_file\" --compression $compression --compression-level $compression_level"
            $BIN package --package-type "$package_type" --input-dir "$input_dir" --output "$output_file" --compression "$compression" --compression-level "$compression_level"
            break
            ;;
        6)  # 退出
            echo "再會！"
            exit 0
            ;;
        *) echo "無效選項，請重新選擇。" ;;
    esac
done

echo ""
echo "命令執行完畢。"
